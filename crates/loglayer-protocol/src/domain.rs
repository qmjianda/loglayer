//! 可共享/持久化领域对象：不透明源引用、版本、内容锚点与权限主体。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// 不透明日志源标识（稳定于源；不含宿主绝对路径）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, Default, TS)]
#[ts(export_to = "rpc/")]
pub struct SourceId(pub String);

/// 不可变源版本：内容变化（追加/截断/替换/编码切换）产生新版本。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, Default, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct SourceVersion {
    pub source_id: SourceId,
    pub generation: u64,
    pub size: u64,
    #[serde(default)]
    pub fingerprint: String,
    #[serde(default)]
    pub encoding: String,
    /// 可选截止字节（cutoff 视图）：绑定后忽略该偏移之后的追加。
    #[serde(default)]
    pub cutoff_bytes: Option<u64>,
}

/// 内容锚定记录：追加/移动后按引文与上下文哈希重定位，否则标记悬空。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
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

/// 可复现证据摘录引用：同一源版本/字节范围重放得到相同哈希。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct EvidenceExcerpt {
    pub source_id: SourceId,
    pub source_version: SourceVersion,
    pub byte_start: u64,
    pub byte_end: u64,
    pub content_hash: String,
    #[serde(default)]
    pub text: String,
}

/// 权限主体类别；本地模式固定为 `Local`（隐含本机主体，无需登录/令牌）。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "snake_case")]
pub enum PrincipalKind {
    #[default]
    Local,
    User,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, Default, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct Principal {
    pub kind: PrincipalKind,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub display_name: Option<String>,
}

impl Principal {
    pub fn local() -> Self {
        Self {
            kind: PrincipalKind::Local,
            id: None,
            display_name: Some("local".into()),
        }
    }
}

/// 单值封套：带单调工作区 revision 的载荷。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct RevisionEnvelope<T> {
    pub workspace_revision: u64,
    pub payload: T,
}

impl<T> RevisionEnvelope<T> {
    pub fn new(workspace_revision: u64, payload: T) -> Self {
        Self {
            workspace_revision,
            payload,
        }
    }
}
