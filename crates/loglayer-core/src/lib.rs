//! LogLayer 原生内核：不可变源版本、稀疏块行目录、匹配/时间/JSON/图层语义。

pub mod anchor;
pub mod bitmap;
pub mod cancel;
pub mod compressed;
pub mod display;
pub mod encoding;
pub mod export;
pub mod json_data;
pub mod managed_dir;
pub mod layers;
pub mod parallel;
pub mod plan;
pub mod render;
pub mod search;
pub mod sha256;
pub mod text_validation;
pub mod source;
pub mod stats;
pub mod time;
pub mod time_index;

pub use anchor::{anchor_for_line, anchor_for_range, content_hash, evidence_for_range, resolve_anchor, AnchorRecord, AnchorResolution, EvidenceRecord};
pub use render::{parse_render_layers, render_line_content, render_visible_rows, RenderLayer, RenderedRow, RowStyleTokens, StyleSegment};
pub use source::{CoreError, LineIndex, SourceFile};
