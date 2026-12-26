//! LogLayer 原生内核：不可变源版本、稀疏块行目录、匹配/时间/JSON/图层语义。

pub mod compressed;
pub mod encoding;
pub mod json_data;
pub mod layers;
pub mod search;
pub mod source;
pub mod time;

pub use source::{CoreError, LineIndex, SourceFile};
