"""
Log Export Layer - 日志导出功能
支持将过滤后的日志导出为 CSV, JSON, TXT 格式
"""
import os
import io
import json
import csv
from datetime import datetime
from pathlib import Path
from typing import List, Dict, Any, Optional


class LogExporter:
    """日志导出器"""
    
    SUPPORTED_FORMATS = ['csv', 'json', 'txt']
    
    def __init__(self, file_id: str, file_path: str):
        self.file_id = file_id
        self.file_path = file_path
        self.file_name = Path(file_path).stem
    
    def export(
        self, 
        lines: List[Dict[str, Any]], 
        output_path: str, 
        format: str = 'txt',
        include_line_numbers: bool = True,
        include_timestamps: bool = False
    ) -> bool:
        """
        导出日志到文件
        
        Args:
            lines: 日志行数据列表，每项包含 {index, content, highlights, ...}
            output_path: 输出文件路径
            format: 导出格式 (csv/json/txt)
            include_line_numbers: 是否包含行号
            include_timestamps: 是否包含时间戳
        
        Returns:
            bool: 导出是否成功
        """
        try:
            format = format.lower()
            if format not in self.SUPPORTED_FORMATS:
                raise ValueError(f"Unsupported format: {format}")
            
            if format == 'csv':
                return self._export_csv(lines, output_path, include_line_numbers)
            elif format == 'json':
                return self._export_json(lines, output_path, include_timestamps)
            elif format == 'txt':
                return self._export_txt(lines, output_path, include_line_numbers)
            
            return False
        except Exception as e:
            print(f"[LogExporter] Error: {e}")
            return False
    
    def _render_csv(self, lines: List[Dict], include_line_numbers: bool) -> str:
        buf = io.StringIO(newline="")
        writer = csv.writer(buf)
        header = (["line_number"] if include_line_numbers else []) + [
            "original_index", "content",
        ]
        writer.writerow(header)
        for i, line in enumerate(lines):
            row = ([i + 1] if include_line_numbers else []) + [
                line.get("index", 0), line.get("content", ""),
            ]
            writer.writerow(row)
        return buf.getvalue()

    def _export_csv(self, lines: List[Dict], output_path: str, include_line_numbers: bool) -> bool:
        try:
            with open(output_path, "w", newline="", encoding="utf-8") as f:
                f.write(self._render_csv(lines, include_line_numbers))
            return True
        except Exception as e:
            print(f"[LogExporter] CSV export error: {e}")
            return False

    def _render_json(self, lines: List[Dict], include_timestamps: bool) -> str:
        export_data = {
            "source_file": self.file_name,
            "exported_at": datetime.now().isoformat() if include_timestamps else None,
            "total_lines": len(lines),
            "lines": [],
        }
        for i, line in enumerate(lines):
            line_data = {
                "line_number": i + 1,
                "original_index": line.get("index", 0),
                "content": line.get("content", ""),
            }
            if line.get("highlights"):
                line_data["highlights"] = line["highlights"]
            if line.get("isMarked"):
                line_data["is_bookmarked"] = True
                if line.get("bookmarkComment"):
                    line_data["bookmark_comment"] = line["bookmarkComment"]
            export_data["lines"].append(line_data)
        return json.dumps(export_data, indent=2, ensure_ascii=False)

    def _export_json(self, lines: List[Dict], output_path: str, include_timestamps: bool) -> bool:
        try:
            with open(output_path, "w", encoding="utf-8") as f:
                f.write(self._render_json(lines, include_timestamps))
            return True
        except Exception as e:
            print(f"[LogExporter] JSON export error: {e}")
            return False

    def _render_txt(self, lines: List[Dict], include_line_numbers: bool) -> str:
        buf = io.StringIO()
        for i, line in enumerate(lines):
            if include_line_numbers:
                buf.write(f"[{i + 1}] ")
            buf.write(line.get("content", ""))
            buf.write("\n")
        return buf.getvalue()

    def _export_txt(self, lines: List[Dict], output_path: str, include_line_numbers: bool) -> bool:
        try:
            with open(output_path, "w", encoding="utf-8") as f:
                f.write(self._render_txt(lines, include_line_numbers))
            return True
        except Exception as e:
            print(f"[LogExporter] TXT export error: {e}")
            return False

    def _collect_visible_lines(self, bridge, max_lines: int = 100000):
        if self.file_id not in bridge._sessions:
            return [], False
        session = bridge._sessions[self.file_id]
        visible_indices = session.visible_indices
        lines_data = []
        if visible_indices is None:
            total_lines = len(session.line_offsets)
            truncated = total_lines > max_lines
            for i in range(min(total_lines, max_lines)):
                line_data = self._read_line_data(session, i)
                if line_data:
                    lines_data.append(line_data)
        else:
            truncated = len(visible_indices) > max_lines
            for visual_idx in range(min(len(visible_indices), max_lines)):
                physical_idx = visible_indices[visual_idx]
                line_data = self._read_line_data(session, physical_idx)
                if line_data:
                    line_data["visual_index"] = visual_idx
                    lines_data.append(line_data)
        return lines_data, truncated

    def export_visible_lines(
        self,
        bridge,
        output_path: str,
        format: str = "txt",
        include_line_numbers: bool = True,
    ) -> bool:
        """导出当前可见的日志行（应用过滤后的结果）。"""
        lines_data, _ = self._collect_visible_lines(bridge)
        return self.export(lines_data, output_path, format, include_line_numbers)

    def render_visible_content(
        self,
        bridge,
        format: str = "txt",
        include_line_numbers: bool = True,
    ) -> Dict[str, Any]:
        """在内存中渲染当前可见行，供浏览器下载接口使用。"""
        format = format.lower()
        if format not in self.SUPPORTED_FORMATS:
            return {"error": f"Unsupported format: {format}"}
        lines_data, truncated = self._collect_visible_lines(bridge)
        if not lines_data:
            return {"error": "没有可导出的可见行"}
        if format == "csv":
            content = self._render_csv(lines_data, include_line_numbers)
        elif format == "json":
            content = self._render_json(lines_data, include_timestamps=False)
        else:
            content = self._render_txt(lines_data, include_line_numbers)
        extension = format
        return {
            "content": content,
            "filename": f"{self.file_name}_filtered.{extension}",
            "truncated": truncated,
            "lineCount": len(lines_data),
            "format": format,
        }

    def _read_line_data(self, session, physical_idx: int) -> Optional[Dict]:
        """读取单行数据"""
        try:
            if physical_idx >= len(session.line_offsets):
                return None
            
            start_off = session.line_offsets[physical_idx]
            end_off = (
                session.line_offsets[physical_idx + 1] 
                if physical_idx + 1 < len(session.line_offsets) 
                else session.size
            )
            
            content = session.read_bytes(start_off, end_off, end_off - start_off).decode(
                'utf-8', errors='replace'
            ).strip()
            
            return {
                'index': physical_idx,
                'content': content
            }
        except Exception:
            return None


# FastAPI 端点集成
def register_export_endpoints(app):
    """注册导出相关的 API 端点"""
    from fastapi import Body
    from pydantic import BaseModel
    
    class ExportRequest(BaseModel):
        file_id: str
        output_path: str
        format: str = 'txt'
        include_line_numbers: bool = True
    
    @app.post("/api/export_logs")
    def export_logs(data: dict = Body(...)):
        """导出日志文件"""
        from bridge import bridge
        
        file_id = data.get('file_id')
        output_path = data.get('output_path')
        format = data.get('format', 'txt')
        include_line_numbers = data.get('include_line_numbers', True)
        
        if file_id not in bridge._sessions:
            return {'success': False, 'error': 'File not found'}
        
        session = bridge._sessions[file_id]
        exporter = LogExporter(file_id, session.path)
        
        success = exporter.export_visible_lines(
            bridge, 
            output_path, 
            format, 
            include_line_numbers
        )
        
        return {'success': success}
