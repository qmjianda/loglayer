//! 流式导出：按窗口从可见结果读取行并直接写入目标 writer，峰值内存有界。

use std::io::{self, Write};

pub const DEFAULT_EXPORT_WINDOW_LINES: usize = 1024;
/// 导出可见视图的规范行数上限：浏览器导出与宿主导出到文件必须使用同一上限。
pub const MAX_EXPORT_LINES: u64 = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Txt,
    Json,
    Csv,
}

impl ExportFormat {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "txt" => Some(Self::Txt),
            "json" => Some(Self::Json),
            "csv" => Some(Self::Csv),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Txt => "txt",
            Self::Json => "json",
            Self::Csv => "csv",
        }
    }
}

pub struct ExportOptions<'a> {
    pub format: ExportFormat,
    pub include_line_numbers: bool,
    pub source_file: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportSummary {
    pub lines_written: u64,
    pub truncated: bool,
}

pub fn write_export<W, F>(
    writer: &mut W,
    total_visible_lines: u64,
    max_lines: Option<u64>,
    options: &ExportOptions<'_>,
    fetch_window: F,
) -> io::Result<ExportSummary>
where
    W: Write,
    F: FnMut(u64, usize) -> io::Result<Vec<(u64, String)>>,
{
    write_export_with_window(
        writer,
        total_visible_lines,
        max_lines,
        options,
        DEFAULT_EXPORT_WINDOW_LINES,
        fetch_window,
    )
}

pub fn write_export_with_window<W, F>(
    writer: &mut W,
    total_visible_lines: u64,
    max_lines: Option<u64>,
    options: &ExportOptions<'_>,
    window_lines: usize,
    mut fetch_window: F,
) -> io::Result<ExportSummary>
where
    W: Write,
    F: FnMut(u64, usize) -> io::Result<Vec<(u64, String)>>,
{
    let window_lines = window_lines.max(1);
    let export_limit = match max_lines {
        Some(max) => total_visible_lines.min(max),
        None => total_visible_lines,
    };
    let truncated = total_visible_lines > export_limit;

    match options.format {
        ExportFormat::Txt => {
            write_txt(writer, export_limit, options, window_lines, &mut fetch_window)?;
        }
        ExportFormat::Csv => {
            write_csv(writer, export_limit, options, window_lines, &mut fetch_window)?;
        }
        ExportFormat::Json => {
            write_json(writer, export_limit, options, window_lines, &mut fetch_window)?;
        }
    }
    Ok(ExportSummary {
        lines_written: export_limit,
        truncated,
    })
}

fn write_txt<W: Write, F>(
    writer: &mut W,
    limit: u64,
    options: &ExportOptions<'_>,
    window_lines: usize,
    fetch_window: &mut F,
) -> io::Result<()>
where
    F: FnMut(u64, usize) -> io::Result<Vec<(u64, String)>>,
{
    let mut written = 0u64;
    while written < limit {
        let count = ((limit - written) as usize).min(window_lines);
        let rows = fetch_window(written, count)?;
        if rows.is_empty() {
            break;
        }
        for (_, content) in &rows {
            if options.include_line_numbers {
                write!(writer, "[{}] ", written + 1)?;
            }
            writer.write_all(content.as_bytes())?;
            writer.write_all(b"\n")?;
            written += 1;
        }
    }
    Ok(())
}

fn write_csv<W: Write, F>(
    writer: &mut W,
    limit: u64,
    options: &ExportOptions<'_>,
    window_lines: usize,
    fetch_window: &mut F,
) -> io::Result<()>
where
    F: FnMut(u64, usize) -> io::Result<Vec<(u64, String)>>,
{
    if options.include_line_numbers {
        writer.write_all(b"line_number,original_index,content\n")?;
    } else {
        writer.write_all(b"original_index,content\n")?;
    }
    let mut written = 0u64;
    while written < limit {
        let count = ((limit - written) as usize).min(window_lines);
        let rows = fetch_window(written, count)?;
        if rows.is_empty() {
            break;
        }
        for (original_index, content) in &rows {
            let escaped = content.replace('"', "\"\"");
            if options.include_line_numbers {
                write!(writer, "{},{},\"{}\"\n", written + 1, original_index, escaped)?;
            } else {
                write!(writer, "{},\"{}\"\n", original_index, escaped)?;
            }
            written += 1;
        }
    }
    Ok(())
}

fn write_json<W: Write, F>(
    writer: &mut W,
    limit: u64,
    options: &ExportOptions<'_>,
    window_lines: usize,
    fetch_window: &mut F,
) -> io::Result<()>
where
    F: FnMut(u64, usize) -> io::Result<Vec<(u64, String)>>,
{
    writer.write_all(b"{\"source_file\":")?;
    serde_json::to_writer(&mut *writer, options.source_file)
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
    write!(
        writer,
        ",\"exported_at\":null,\"total_lines\":{},\"lines\":[",
        limit
    )?;
    let mut written = 0u64;
    while written < limit {
        let count = ((limit - written) as usize).min(window_lines);
        let rows = fetch_window(written, count)?;
        if rows.is_empty() {
            break;
        }
        for (original_index, content) in &rows {
            if written > 0 {
                writer.write_all(b",")?;
            }
            write!(
                writer,
                "{{\"line_number\":{},\"original_index\":{},\"content\":",
                written + 1,
                original_index
            )?;
            serde_json::to_writer(&mut *writer, content)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
            writer.write_all(b"}")?;
            written += 1;
        }
    }
    writer.write_all(b"]}")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fetch_for(total: u64, max_requested: &mut usize) -> impl FnMut(u64, usize) -> io::Result<Vec<(u64, String)>> + '_ {
        move |start, count| {
            *max_requested = (*max_requested).max(count);
            let end = (start + count as u64).min(total);
            Ok((start..end)
                .map(|i| {
                    (
                        i + 100,
                        if i == 2 {
                            "line \"two\", with quote".to_string()
                        } else {
                            format!("line {i}")
                        },
                    )
                })
                .collect())
        }
    }

    #[test]
    fn txt_csv_json_output_matches_reference_semantics() {
        let options = ExportOptions {
            format: ExportFormat::Txt,
            include_line_numbers: true,
            source_file: "sample",
        };
        let mut max_req = 0;
        let mut out = Vec::new();
        let summary = write_export_with_window(
            &mut out,
            5,
            None,
            &options,
            2,
            fetch_for(5, &mut max_req),
        )
        .unwrap();
        assert_eq!(summary, ExportSummary { lines_written: 5, truncated: false });
        assert!(max_req <= 2);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "[1] line 0\n[2] line 1\n[3] line \"two\", with quote\n[4] line 3\n[5] line 4\n"
        );

        let mut out = Vec::new();
        write_export_with_window(
            &mut out,
            5,
            None,
            &ExportOptions {
                format: ExportFormat::Csv,
                include_line_numbers: false,
                source_file: "sample",
            },
            3,
            fetch_for(5, &mut max_req),
        )
        .unwrap();
        let csv = String::from_utf8(out).unwrap();
        assert_eq!(
            csv,
            "original_index,content\n100,\"line 0\"\n101,\"line 1\"\n102,\"line \"\"two\"\", with quote\"\n103,\"line 3\"\n104,\"line 4\"\n"
        );

        let mut out = Vec::new();
        let max_lines = Some(3);
        let summary = write_export_with_window(
            &mut out,
            5,
            max_lines,
            &ExportOptions {
                format: ExportFormat::Json,
                include_line_numbers: true,
                source_file: "sample",
            },
            2,
            fetch_for(5, &mut max_req),
        )
        .unwrap();
        assert_eq!(
            summary,
            ExportSummary { lines_written: 3, truncated: true }
        );
        let value: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(value["source_file"], "sample");
        assert_eq!(value["exported_at"], serde_json::Value::Null);
        assert_eq!(value["total_lines"], 3);
        assert_eq!(value["lines"].as_array().unwrap().len(), 3);
        assert_eq!(value["lines"][2]["line_number"], 3);
        assert_eq!(value["lines"][2]["original_index"], 102);
        assert_eq!(value["lines"][2]["content"], "line \"two\", with quote");
    }

    #[test]
    fn large_streaming_export_keeps_window_bounded() {
        let total = 200_000u64;
        let window = DEFAULT_EXPORT_WINDOW_LINES;
        let mut max_requested = 0usize;
        let mut max_rows = 0usize;
        let mut sink = io::sink();
        let summary = write_export(
            &mut sink,
            total,
            None,
            &ExportOptions {
                format: ExportFormat::Csv,
                include_line_numbers: true,
                source_file: "large",
            },
            |start, count| {
                max_requested = max_requested.max(count);
                let end = (start + count as u64).min(total);
                let rows: Vec<(u64, String)> = (start..end)
                    .map(|i| (i, format!("row {i} payload payload")))
                    .collect();
                max_rows = max_rows.max(rows.len());
                Ok(rows)
            },
        )
        .unwrap();
        assert_eq!(summary.lines_written, total);
        assert!(!summary.truncated);
        assert!(max_requested <= window);
        assert!(max_rows <= window);
    }

    #[test]
    fn empty_and_fetch_error_paths() {
        let mut out = Vec::new();
        let summary = write_export(
            &mut out,
            0,
            None,
            &ExportOptions {
                format: ExportFormat::Json,
                include_line_numbers: true,
                source_file: "empty",
            },
            |_, _| panic!("must not fetch when empty"),
        )
        .unwrap();
        assert_eq!(summary.lines_written, 0);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "{\"source_file\":\"empty\",\"exported_at\":null,\"total_lines\":0,\"lines\":[]}"
        );

        let mut out = Vec::new();
        let error = write_export(
            &mut out,
            10,
            None,
            &ExportOptions {
                format: ExportFormat::Txt,
                include_line_numbers: false,
                source_file: "x",
            },
            |_, _| Err(io::Error::new(io::ErrorKind::Other, "boom")),
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "boom");
    }
}
