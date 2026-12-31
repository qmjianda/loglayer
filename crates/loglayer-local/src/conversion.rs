//! 非法日志转换服务与协议 DTO 映射。

use loglayer_core::text_validation as tv;
use loglayer_protocol::{
    ConversionOperationDto, ConversionPolicyDto, ConversionResultDto, ConvertedFromDto,
    EncodingOption, TextInspectionDto, TextInspectionSnapshotDto,
};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn inspection_to_dto(inspection: &tv::TextInspection) -> TextInspectionDto {
    TextInspectionDto {
        schema_version: inspection.schema_version,
        status: inspection.status.clone(),
        encoding: inspection.encoding.clone(),
        encoding_label: inspection.encoding_label.clone(),
        requested_encoding: inspection.requested_encoding.clone(),
        encoding_source: inspection.encoding_source.clone(),
        invalid_bytes: inspection.invalid_bytes,
        nul_count: inspection.nul_count,
        max_invalid_span: inspection.max_invalid_span,
        samples: inspection
            .samples
            .iter()
            .map(|sample| {
                format!(
                    "byteOffset={} line={} kind={} length={}",
                    sample.byte_offset, sample.line, sample.kind, sample.length
                )
            })
            .collect(),
        convertible: inspection.convertible,
        policies: inspection
            .policies
            .iter()
            .map(|policy| ConversionPolicyDto {
                id: policy.id.clone(),
                label: policy.label.clone(),
                description: policy.description.clone(),
                lossy: policy.lossy,
            })
            .collect(),
        candidate_encodings: inspection
            .candidate_encodings
            .iter()
            .map(|candidate| EncodingOption {
                id: candidate.id.clone(),
                label: candidate.label.clone(),
            })
            .collect(),
        recommended_encoding: inspection.recommended_encoding.clone(),
        alternate_encodings: inspection.alternate_encodings.clone(),
        policy_id: inspection.policy_id.clone(),
        preview: inspection.preview.clone(),
        preview_truncated: inspection.preview_truncated,
        snapshot: inspection
            .snapshot
            .as_ref()
            .map(|snapshot| TextInspectionSnapshotDto {
                path: snapshot.path.clone(),
                device: snapshot.device,
                inode: snapshot.inode,
                size: snapshot.size,
                mtime_ms: snapshot.mtime_ms,
                cutoff_byte: snapshot.cutoff_byte,
                sha256: snapshot.sha256.clone(),
            }),
        reason: inspection.reason.clone(),
    }
}

pub fn snapshot_dto_to_core(snapshot: &TextInspectionSnapshotDto) -> tv::TextFileSnapshot {
    tv::TextFileSnapshot {
        path: snapshot.path.clone(),
        device: snapshot.device,
        inode: snapshot.inode,
        size: snapshot.size,
        mtime_ms: snapshot.mtime_ms,
        cutoff_byte: snapshot.cutoff_byte,
        sha256: snapshot.sha256.clone(),
    }
}

pub fn converted_from_to_dto(meta: &tv::ConvertedFromMetadata) -> ConvertedFromDto {
    ConvertedFromDto {
        source_path: meta.source_path.clone(),
        source_name: if meta.source_name.is_empty() {
            None
        } else {
            Some(meta.source_name.clone())
        },
        encoding: meta.encoding.clone(),
        policy_id: meta.policy_id.clone(),
        converted_at: meta.converted_at,
        source_sha256: meta.source_sha256.clone(),
        output_sha256: meta.output_sha256.clone(),
        replacements: meta.replacements.clone(),
        record_path: meta.record_path.clone(),
    }
}

struct ConversionOperationState {
    operation_id: String,
    status: String,
    progress: f64,
    file_id: Option<String>,
    source_path: String,
    encoding: Option<String>,
    policy_id: String,
    result: Option<ConversionResultDto>,
    error: Option<String>,
    code: Option<String>,
    cancel: Arc<AtomicBool>,
}

impl ConversionOperationState {
    fn dto(&self) -> ConversionOperationDto {
        ConversionOperationDto {
            operation_id: self.operation_id.clone(),
            status: self.status.clone(),
            progress: self.progress,
            file_id: self.file_id.clone(),
            source_path: Some(self.source_path.clone()),
            encoding: self.encoding.clone(),
            policy_id: Some(self.policy_id.clone()),
            result: self.result.clone(),
            error: self.error.clone(),
            code: self.code.clone(),
        }
    }
}

static OP_COUNTER: AtomicU64 = AtomicU64::new(1);
/// 已完成/取消操作保留上限；超出时淘汰编号最旧的非活动操作，活动操作与最新操作保留。
const MAX_RETAINED_OPERATIONS: usize = 64;

fn operation_order(operation_id: &str) -> u64 {
    operation_id
        .strip_prefix("conv-")
        .and_then(|rest| rest.split('-').next())
        .and_then(|counter| counter.parse::<u64>().ok())
        .unwrap_or(u64::MAX)
}

fn operation_id() -> String {
    let mut bytes = [0u8; 8];
    let _ = getrandom::fill(&mut bytes);
    let suffix: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let counter = OP_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("conv-{counter}-{suffix}")
}

pub struct ConversionService {
    operations: Mutex<HashMap<String, Arc<Mutex<ConversionOperationState>>>>,
    max_pending: usize,
}

impl Default for ConversionService {
    fn default() -> Self {
        Self::new()
    }
}

impl ConversionService {
    pub fn new() -> Self {
        Self {
            operations: Mutex::new(HashMap::new()),
            max_pending: 8,
        }
    }

    pub fn submit(
        &self,
        file_id: Option<String>,
        source_path: String,
        snapshot: tv::TextFileSnapshot,
        encoding: Option<String>,
        policy_id: String,
    ) -> Result<ConversionOperationDto, (String, String)> {
        if !tv::is_supported_conversion_policy(&policy_id) {
            return Err((
                "unsupported_policy".into(),
                format!("Unsupported conversion policy: {policy_id:?}"),
            ));
        }
        if snapshot.sha256.len() != 64 || snapshot.cutoff_byte > snapshot.size {
            return Err(("invalid_snapshot".into(), "invalid snapshot".into()));
        }
        let canonical_encoding = match encoding.as_deref() {
            None | Some("") => Some("utf-8".to_string()),
            Some(value) => Some(
                loglayer_core::encoding::normalize_encoding(value)
                    .ok_or_else(|| {
                        (
                            "unsupported_encoding".into(),
                            format!("Unsupported encoding: {value:?}"),
                        )
                    })?
                    .to_string(),
            ),
        };
        let mut operations = self.operations.lock().unwrap();
        let active = operations
            .values()
            .filter(|entry| {
                entry
                    .lock()
                    .map(|op| op.status == "queued" || op.status == "running")
                    .unwrap_or(false)
            })
            .count();
        if active >= self.max_pending {
            return Err((
                "conversion_queue_full".into(),
                "conversion queue is full".into(),
            ));
        }
        let output_dir = tv::resolve_conversion_output_dir(Path::new(&source_path))
            .map_err(|error| ("output_unavailable".into(), error.to_string()))?;
        let id = operation_id();
        let state = Arc::new(Mutex::new(ConversionOperationState {
            operation_id: id.clone(),
            status: "queued".into(),
            progress: 0.0,
            file_id,
            source_path: source_path.clone(),
            encoding: canonical_encoding.clone(),
            policy_id: policy_id.clone(),
            result: None,
            error: None,
            code: None,
            cancel: Arc::new(AtomicBool::new(false)),
        }));
        let dto = state.lock().unwrap().dto();
        operations.insert(id.clone(), state.clone());
        Self::prune_finished_operations(&mut operations);
        drop(operations);

        std::thread::spawn(move || {
            {
                let mut op = state.lock().unwrap();
                if op.cancel.load(Ordering::SeqCst) || op.status == "cancelled" {
                    return;
                }
                op.status = "running".into();
                op.progress = 0.05;
            }
            let cancel = state.lock().unwrap().cancel.clone();
            let cancel_flag = cancel.clone();
            let check = move || cancel_flag.load(Ordering::SeqCst);
            let result = tv::convert_log_file_snapshot(
                Path::new(&source_path),
                &snapshot,
                canonical_encoding.as_deref(),
                &policy_id,
                &output_dir,
                Some(&check),
            );
            let mut op = state.lock().unwrap();
            if op.cancel.load(Ordering::SeqCst) || op.status == "cancelled" {
                if let Ok(record) = &result {
                    let _ = std::fs::remove_file(&record.output_path);
                    let _ = std::fs::remove_file(&record.record_path);
                }
                op.status = "cancelled".into();
                op.code = Some("conversion_cancelled".into());
                op.error = Some("conversion cancelled".into());
                op.result = None;
                return;
            }
            match result {
                Ok(record) => {
                    op.status = "succeeded".into();
                    op.progress = 1.0;
                    op.result = Some(ConversionResultDto {
                        ok: true,
                        output_path: Some(record.output_path),
                        output_file: Some(record.output_file),
                        output_sha256: Some(record.output_sha256),
                        record_path: Some(record.record_path),
                    });
                }
                Err(tv::ConversionError::Cancelled) => {
                    op.status = "cancelled".into();
                    op.code = Some("conversion_cancelled".into());
                    op.error = Some("conversion cancelled".into());
                }
                Err(tv::ConversionError::SourceChanged(message)) => {
                    op.status = "failed".into();
                    op.code = Some("source_changed".into());
                    op.error = Some(message);
                }
                Err(tv::ConversionError::OutputInvalid(message)) => {
                    op.status = "failed".into();
                    op.code = Some("output_invalid".into());
                    op.error = Some(message);
                }
                Err(tv::ConversionError::Io(error)) => {
                    op.status = "failed".into();
                    op.code = Some("conversion_failed".into());
                    op.error = Some(error.to_string());
                }
                Err(tv::ConversionError::InvalidInput(message)) => {
                    op.status = "failed".into();
                    op.code = Some("invalid_input".into());
                    op.error = Some(message);
                }
            }
        });
        Ok(dto)
    }

    /// 淘汰超出上限的最旧非活动操作，避免已完成操作表随转换次数无界增长。
    fn prune_finished_operations(
        operations: &mut HashMap<String, Arc<Mutex<ConversionOperationState>>>,
    ) {
        if operations.len() <= MAX_RETAINED_OPERATIONS {
            return;
        }
        let mut finished: Vec<(u64, String)> = Vec::new();
        for (id, entry) in operations.iter() {
            if let Ok(op) = entry.lock() {
                if op.status != "queued" && op.status != "running" {
                    finished.push((operation_order(id), id.clone()));
                }
            }
        }
        finished.sort_unstable_by_key(|(order, _)| *order);
        let mut excess = operations.len().saturating_sub(MAX_RETAINED_OPERATIONS);
        for (_, id) in finished {
            if excess == 0 {
                break;
            }
            if operations.remove(&id).is_some() {
                excess -= 1;
            }
        }
    }

    pub fn get(&self, operation_id: &str) -> Option<ConversionOperationDto> {
        let operations = self.operations.lock().unwrap();
        operations
            .get(operation_id)
            .and_then(|entry| entry.lock().ok().map(|op| op.dto()))
    }

    pub fn cancel(&self, operation_id: &str) -> Option<ConversionOperationDto> {
        let operations = self.operations.lock().unwrap();
        let entry = operations.get(operation_id)?;
        let mut op = entry.lock().unwrap();
        if op.status == "queued" || op.status == "running" {
            op.cancel.store(true, Ordering::SeqCst);
            op.status = "cancelled".into();
            op.code = Some("conversion_cancelled".into());
            op.error = Some("conversion cancelled".into());
        }
        Some(op.dto())
    }
}

#[allow(dead_code)]
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn fake_state(id: &str, status: &str) -> Arc<Mutex<ConversionOperationState>> {
        Arc::new(Mutex::new(ConversionOperationState {
            operation_id: id.to_string(),
            status: status.to_string(),
            progress: if status == "succeeded" { 1.0 } else { 0.0 },
            file_id: None,
            source_path: "/tmp/fake.log".into(),
            encoding: Some("utf-8".into()),
            policy_id: "replace-invalid-nul-v1".into(),
            result: None,
            error: None,
            code: None,
            cancel: Arc::new(AtomicBool::new(false)),
        }))
    }

    #[test]
    fn finished_operations_are_pruned_but_active_and_newest_retained() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.log");
        std::fs::write(&path, b"ERROR bad \x81 byte\n").unwrap();
        let inspection =
            loglayer_core::text_validation::inspect_log_file(&path, Some("utf-8"), None).unwrap();
        let snapshot = inspection.snapshot.unwrap();
        let service = ConversionService::new();
        {
            let mut ops = service.operations.lock().unwrap();
            for i in 1..=80 {
                let id = format!("conv-{i}-deadbeef");
                ops.insert(id.clone(), fake_state(&id, "succeeded"));
            }
            ops.insert("conv-0-active".into(), fake_state("conv-0-active", "queued"));
        }
        let started = service
            .submit(
                None,
                path.to_string_lossy().to_string(),
                snapshot,
                Some("utf-8".into()),
                "replace-invalid-nul-v1".into(),
            )
            .unwrap();
        let ops = service.operations.lock().unwrap();
        assert!(
            ops.len() <= 64,
            "finished operations must be pruned to bounded window, got {}",
            ops.len()
        );
        assert!(ops.contains_key("conv-0-active"), "active/queued operations must be retained");
        assert!(ops.contains_key("conv-80-deadbeef"), "newest finished operations should be retained");
        assert!(!ops.contains_key("conv-1-deadbeef"), "oldest finished operations should be pruned");
        drop(ops);
        let _ = service.cancel(&started.operation_id);
    }

    #[test]
    fn extraction_policy_is_accepted_and_produces_strings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("core-strings.log");
        std::fs::write(&path, b"\x7fELF\x00\x00\x00\x00\x00core-token\x00ab\x00").unwrap();
        let inspection =
            loglayer_core::text_validation::inspect_log_file(&path, None, None).unwrap();
        assert_eq!(inspection.status, "binary");
        let snapshot = inspection.snapshot.unwrap();
        let service = ConversionService::new();
        let started = service
            .submit(
                None,
                path.to_string_lossy().to_string(),
                snapshot,
                None,
                "extract-printable-strings-v1".into(),
            )
            .expect("提取策略应被转换服务接受");
        let mut current = started;
        for _ in 0..200 {
            current = service.get(&current.operation_id).unwrap();
            if current.status != "queued" && current.status != "running" {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(current.status, "succeeded", "error: {:?}", current.error);
        let output_path = current.result.expect("result").output_path.unwrap();
        let bytes = std::fs::read(output_path).unwrap();
        assert_eq!(bytes, b"core-token\n");
    }
}
