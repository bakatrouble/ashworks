//! `flex-config-cli` (FLEX-152): compiler configuration defined ONCE
//! per config group as a struct annotated with
//! `#[derive(FlexConfig)]` + `#[flex(...)]` per field (the
//! `flex-config-derive` proc-macro). One definition generates, at
//! compile time, every front surface:
//!
//! - clap integration (`Args`/`FromArgMatches`, compat + GNU alias
//!   spellings, value parsers, multiplicity, defaults-by-absence) —
//!   the compat `Command` is `MxmlcArgs::compat_command()`, fed
//!   through [`normalize::normalize_java_flags`] (single-dash Java
//!   longs, `+=` appends, `+flexlib` tokens; moved here from
//!   `mxmlc-cli`, behavior identical);
//! - the TOML (serde) surface (per-field `toml` keys);
//! - merge/env glue (`FlexConfigGroup`: generated `field_meta`,
//!   `merge_over`, `apply_env`).
//!
//! The `field_meta` slices are emitted by the derive from the same
//! attributes, so metadata/command/serde coherence is compile-time
//! by construction (the tests pin the top-level composition).
//! Env is an explicit layer ([`merge::apply_env`],
//! [`merge::resolved_flexlib`]), not clap `env` attributes: the only
//! env read today is `FLEX_HOME`, whose `frameworks` append clap
//! cannot express (see `docs/workflow/config-crate.md`).
//!
//! Precedence: baked-in defaults < `flex-config.xml` (`flex-config`
//! crate) < TOML < env < CLI. Slice 1 proves equivalence against the
//! current `mxmlc-cli` `Args` (`tests/unit/equivalence.rs`);
//! `mxmlc-cli` is unchanged except visibility widening.

// Derive-generated code references `::flex_config_cli::...` (also
// when used inside this crate by the groups themselves).
extern crate self as flex_config_cli;

pub mod compiler;
pub mod defaults;
pub mod diagnostics;
pub mod dotted;
pub mod group;
pub mod invocation;
pub mod merge;
pub mod mxmlc_args;
pub mod normalize;
pub mod optimizer;
pub mod output;
pub mod paths;
pub mod swc_rsl;

/// Derive macro re-export (`#[derive(FlexConfig)]`); generated code
/// targets the `clap`/`serde` re-exports below so downstream users
/// need only this crate.
pub use flex_config_derive::FlexConfig;

pub use clap;
pub use serde;

pub use group::{FieldMeta, FlexConfigGroup, all_metadata};
pub use mxmlc_args::MxmlcArgs;
pub use normalize::{ambiguous_list_var, normalize_java_flags, split_multi};
