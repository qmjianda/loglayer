//! LogLayer 类型化协议与领域标识（local/team 宿主共享的单一契约）。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
pub struct SourceId(pub String);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
pub struct SourceVersion {
    pub source_id: SourceId,
    pub generation: u64,
    pub size: u64,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
pub struct ContentAnchor {
    pub source_id: SourceId,
    pub source_version: SourceVersion,
    pub byte_start: u64,
    pub byte_end: u64,
    pub quote_hash: String,
    #[serde(default)]
    pub quote: String,
    #[serde(default)]
    pub context_before: String,
    #[serde(default)]
    pub context_after: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RpcErrorCode {
    InvalidInput,
    NotFound,
    Unavailable,
    Cancelled,
    Stale,
    Conflict,
    Unauthorized,
    Internal,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RpcError {
    pub code: RpcErrorCode,
    pub message: String,
    #[serde(default)]
    pub request_id: Option<String>,
    #[serde(default)]
    pub context: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RevisionEnvelope<T> {
    pub workspace_revision: u64,
    pub payload: T,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_and_source_round_trip() {
        let err = RpcError {
            code: RpcErrorCode::InvalidInput,
            message: "bad".into(),
            request_id: Some("r1".into()),
            context: BTreeMap::new(),
        };
        let json = serde_json::to_string(&err).unwrap();
        let back: RpcError = serde_json::from_str(&json).unwrap();
        assert_eq!(err, back);
        let source = SourceId("s1".into());
        let envelope = RevisionEnvelope { workspace_revision: 3, payload: source };
        let encoded = serde_json::to_string(&envelope).unwrap();
        let decoded: RevisionEnvelope<SourceId> = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.workspace_revision, 3);
        assert_eq!(decoded.payload.0, "s1");
    }
}
