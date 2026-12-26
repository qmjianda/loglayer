//! LogLayer 原生内核：不可变源版本、稀疏块行目录、匹配/时间/JSON/图层语义。

pub mod bitmap;
pub mod cancel;
pub mod compressed;
pub mod encoding;
pub mod export;
pub mod json_data;
pub mod layers;
pub mod plan;
pub mod search;
pub mod source;
pub mod time;
pub mod time_index;

pub use source::{CoreError, LineIndex, SourceFile};
