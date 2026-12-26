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
    /// 非 UTF-8 引文/上下文的原始字节十六进制（UTF-8 源省略；旧锚点缺省回退文本字节）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote_raw_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_before_raw_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_after_raw_hex: Option<String>,
    /// 内容被替换且引文/上下文无法重定位时标记悬空；保留原记录与注释。
    #[serde(default)]
    pub dangling: bool,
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


#[cfg(test)]
mod domain_tests {
    use super::*;
    use serde_json::{json, Value};

    fn version(cutoff: Option<u64>) -> SourceVersion {
        SourceVersion {
            source_id: SourceId("src-001".into()),
            generation: 3,
            size: 128,
            fingerprint: "0123456789abcdef".into(),
            encoding: "utf-8".into(),
            cutoff_bytes: cutoff,
        }
    }

    #[test]
    fn content_anchor_and_evidence_serialize_without_filesystem_paths() {
        let anchor = ContentAnchor {
            source_id: SourceId("src-001".into()),
            source_version: version(None),
            byte_start: 10,
            byte_end: 20,
            quote_hash: "abcdef0123456789".into(),
            quote: "needle".into(),
            context_before: "before".into(),
            context_after: "after".into(),
            quote_raw_hex: None,
            context_before_raw_hex: None,
            context_after_raw_hex: None,
            dangling: false,
        };
        let evidence = EvidenceExcerpt {
            source_id: SourceId("src-001".into()),
            source_version: version(Some(64)),
            byte_start: 10,
            byte_end: 20,
            content_hash: "abcdef0123456789".into(),
            text: "needle".into(),
        };
        let anchor_json = serde_json::to_value(&anchor).unwrap();
        let evidence_json = serde_json::to_value(&evidence).unwrap();
        for value in [&anchor_json, &evidence_json] {
            let text = value.to_string();
            assert!(!text.contains("/home/"));
            assert!(!text.contains("C:\\"));
            assert!(!text.contains("\\\\"));
            assert_eq!(value["sourceId"], json!("src-001"));
        }
        assert_eq!(anchor_json["sourceVersion"]["cutoffBytes"], Value::Null);
        assert_eq!(evidence_json["sourceVersion"]["cutoffBytes"], json!(64));
        assert_eq!(anchor_json["dangling"], json!(false));

        // 反序列化兼容缺少新增可选字段的旧锚点
        let legacy = json!({
            "sourceId": "src-001",
            "sourceVersion": {
                "sourceId": "src-001",
                "generation": 3,
                "size": 128,
                "fingerprint": "fp",
                "encoding": "utf-8",
                "cutoffBytes": null
            },
            "byteStart": 10,
            "byteEnd": 20,
            "quoteHash": "abcdef0123456789",
            "quote": "needle",
            "contextBefore": "before",
            "contextAfter": "after"
        });
        let parsed: ContentAnchor = serde_json::from_value(legacy).unwrap();
        assert!(!parsed.dangling);
        let roundtrip: ContentAnchor =
            serde_json::from_value(serde_json::to_value(&anchor).unwrap()).unwrap();
        assert_eq!(roundtrip, anchor);
    }

    #[test]
    fn source_version_cutoff_roundtrips() {
        let base = version(None);
        let cutoff = version(Some(64));
        assert_ne!(base, cutoff);
        let parsed: SourceVersion =
            serde_json::from_value(serde_json::to_value(&cutoff).unwrap()).unwrap();
        assert_eq!(parsed, cutoff);
        assert_eq!(parsed.cutoff_bytes, Some(64));
    }
}
