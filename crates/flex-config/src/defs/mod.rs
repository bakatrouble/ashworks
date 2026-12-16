//! Shared setting definitions (FLEX-152 slice 3a): the config
//! groups whose fields have identical semantics, defaults, and
//! parse shapes in both `mxmlc` and `compc` (per the Java flag
//! tables: `ToolsConfiguration`/`Configuration` for `flexlib`/
//! `configname`/`output`/`target-player`/`link-report`, and the
//! Rust-port structured-diagnostics flags shared by both drivers),
//! defined exactly once here on `#[derive(FlexConfig)]` and
//! consumed by both CLIs. Groups whose shapes diverge between the
//! CLIs (list arity `0..=1` vs single-value, alias-pair vs single
//! alias fields, `Option<String>` toggles, mxmlc-only presence)
//! stay per-consumer; see `docs/workflow/config-crate.md` for the
//! evidence-based split table with Java citations.

pub mod diagnostics;
pub mod output;
pub mod tokens;

pub use diagnostics::Diagnostics;
pub use output::{OutputFile, TargetPlayer};
pub use tokens::InvocationTokens;
