//! 非法日志文件检查、受管转换与来源追溯的共享协议 DTO。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct TextInspectionSnapshotDto {
    pub path: String,
    pub device: i64,
    pub inode: i64,
    pub size: u64,
    pub mtime_ms: i64,
    pub cutoff_byte: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct ConversionPolicyDto {
    pub id: String,
    pub label: String,
    pub description: String,
    pub lossy: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct TextInspectionDto {
    pub schema_version: u32,
    pub status: String,
    pub encoding: String,
    pub encoding_label: String,
    pub requested_encoding: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoding_source: Option<String>,
    pub invalid_bytes: u64,
    pub nul_count: u64,
    pub max_invalid_span: u64,
    #[serde(default)]
    pub samples: Vec<String>,
    pub convertible: bool,
    #[serde(default)]
    pub policies: Vec<ConversionPolicyDto>,
    #[serde(default)]
    pub candidate_encodings: Vec<crate::rpc::EncodingOption>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recommended_encoding: Option<String>,
    #[serde(default)]
    pub alternate_encodings: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_id: Option<String>,
    pub preview: String,
    pub preview_truncated: bool,
    pub snapshot: Option<TextInspectionSnapshotDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct ConversionResultDto {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct ConversionOperationDto {
    pub operation_id: String,
    pub status: String,
    pub progress: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<ConversionResultDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct ConvertedFromDto {
    pub source_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub converted_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_sha256: Option<String>,
    #[serde(default)]
    pub replacements: BTreeMap<String, u64>,
    pub record_path: String,
}
