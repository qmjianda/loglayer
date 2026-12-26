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
        if policy_id != tv::DEFAULT_POLICY_ID {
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
