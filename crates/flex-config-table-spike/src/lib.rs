//! FLEX-307 spike: a data-driven option table driving four front
//! ends (legacy Java argv, modern clap, flat TOML, env) into one
//! [`ConfigBuffer`], plus a typed read view. Spike code only: not
//! wired into any CLI, not a workspace member (see Cargo.toml and
//! `docs/workflow/config-option-table.md`).
//!
//! The table rows in [`table`] are transcribed from the current
//! `#[derive(FlexConfig)]` definitions for compc `Toggles` +
//! `load-config`, and the shared `Diagnostics`, `OutputFile` and
//! `InvocationTokens` groups in `flex-config::defs`.

#![forbid(unsafe_code)]

pub mod buffer;
pub mod clap_build;
pub mod def;
pub mod legacy;
pub mod table;
pub mod toml_env;
pub mod view;

pub use buffer::{ConfigBuffer, ParseError, Source, TrackedValue, Value};
pub use def::{Arity, Merge, OptionDef, ValueKind};
pub use table::PROTOTYPE_TABLE;
