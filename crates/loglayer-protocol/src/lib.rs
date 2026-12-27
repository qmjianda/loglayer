//! LogLayer 类型化协议与领域标识（local/team 宿主共享的单一契约）。

mod domain;
mod error;
pub mod invalid_log;
mod rpc;

pub use domain::*;
pub use error::*;
pub use invalid_log::*;
pub use rpc::*;

/// 协议版本：客户端与服务端握手时校验；结构不兼容变更必须递增。
pub const RPC_PROTOCOL_VERSION: u32 = 3;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_and_source_round_trip() {
        let err = RpcError {
            code: RpcErrorCode::InvalidInput,
            message: "bad".into(),
            request_id: Some("r1".into()),
            context: std::collections::BTreeMap::new(),
            inspection: None,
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
