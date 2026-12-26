//! 结构化错误分类：客户端按分类展示错误、静默丢弃过期或取消结果。

use crate::invalid_log::TextInspectionDto;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, TS)]
#[ts(export_to = "rpc/")]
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
    InvalidTextFile,
    EncodingMismatch,
    BinaryFile,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct RpcError {
    pub code: RpcErrorCode,
    pub message: String,
    #[serde(default)]
    pub request_id: Option<String>,
    #[serde(default)]
    pub context: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inspection: Option<TextInspectionDto>,
}

impl RpcError {
    pub fn new(code: RpcErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            request_id: None,
            context: BTreeMap::new(),
            inspection: None,
        }
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new(RpcErrorCode::InvalidInput, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(RpcErrorCode::NotFound, message)
    }

    pub fn unavailable(message: impl Into<String>) -> Self {
        Self::new(RpcErrorCode::Unavailable, message)
    }

    pub fn cancelled(message: impl Into<String>) -> Self {
        Self::new(RpcErrorCode::Cancelled, message)
    }

    pub fn stale(message: impl Into<String>) -> Self {
        Self::new(RpcErrorCode::Stale, message)
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(RpcErrorCode::Conflict, message)
    }

    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(RpcErrorCode::Unauthorized, message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(RpcErrorCode::Internal, message)
    }

    pub fn with_request_id(mut self, request_id: impl Into<String>) -> Self {
        self.request_id = Some(request_id.into());
        self
    }

    pub fn with_context(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.context.insert(key.into(), value.into());
        self
    }

    pub fn with_inspection(mut self, inspection: TextInspectionDto) -> Self {
        self.inspection = Some(inspection);
        self
    }

    /// 请求被取消：调用方静默结束，不向用户报错。
    pub fn is_cancelled(&self) -> bool {
        self.code == RpcErrorCode::Cancelled
    }

    /// 结果已过期（旧源版本/旧视图 revision/旧工作区）：调用方丢弃。
    pub fn is_stale(&self) -> bool {
        matches!(self.code, RpcErrorCode::Stale | RpcErrorCode::Conflict)
    }

    /// 过期/取消不应作为普通错误打扰用户。
    pub fn is_silent(&self) -> bool {
        matches!(self.code, RpcErrorCode::Cancelled | RpcErrorCode::Stale)
    }

    /// 是否值得调用方自动重试（仅暂时不可用）。
    pub fn is_retryable(&self) -> bool {
        self.code == RpcErrorCode::Unavailable
    }

    /// 是否属于客户端输入/权限类错误（需要用户可见反馈）。
    pub fn is_user_actionable(&self) -> bool {
        matches!(
            self.code,
            RpcErrorCode::InvalidInput
                | RpcErrorCode::NotFound
                | RpcErrorCode::Unauthorized
                | RpcErrorCode::Conflict
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_classification_for_invalid_stale_cancelled() {
        let invalid = RpcError::invalid_input("bad layer")
            .with_request_id("r1")
            .with_context("layerId", "L1");
        assert_eq!(invalid.code, RpcErrorCode::InvalidInput);
        assert!(invalid.is_user_actionable());
        assert!(!invalid.is_silent());
        assert!(!invalid.is_retryable());

        let stale = RpcError::stale("source version changed").with_request_id("r2");
        assert!(stale.is_stale());
        assert!(stale.is_silent());
        assert!(!stale.is_user_actionable());

        let conflict = RpcError::conflict("workspace revision mismatch");
        assert!(conflict.is_stale());
        assert!(!conflict.is_silent());

        let cancelled = RpcError::cancelled("superseded").with_request_id("r3");
        assert!(cancelled.is_cancelled());
        assert!(cancelled.is_silent());
        assert!(!cancelled.is_user_actionable());

        let unavailable = RpcError::unavailable("busy");
        assert!(unavailable.is_retryable());
        assert!(!unavailable.is_silent());
    }

    #[test]
    fn structured_error_serialization_preserves_context() {
        let err = RpcError::not_found("file not open")
            .with_request_id("req-7")
            .with_context("fileId", "f1");
        let value = serde_json::to_value(&err).unwrap();
        assert_eq!(value["code"], "not_found");
        assert_eq!(value["message"], "file not open");
        assert_eq!(value["requestId"], "req-7");
        assert_eq!(value["context"]["fileId"], "f1");
        let back: RpcError = serde_json::from_value(value).unwrap();
        assert_eq!(back, err);
    }
}
