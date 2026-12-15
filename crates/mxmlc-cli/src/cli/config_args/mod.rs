//! `mxmlc` setting definitions (FLEX-152 slice 2): the single home
//! for every `mxmlc` flag definition, as `#[derive(FlexConfig)]`
//! config groups flattened into [`mxmlc_args::MxmlcArgs`] (plus the
//! `incremental_cache_dir` field on `Compiler`). The derive
//! (`flex-config-derive`) generates the clap, serde/TOML, and
//! merge/env surfaces from these definitions; the generic runtime
//! they generate against (`FlexConfigGroup`, field metadata, argv
//! normalization) lives in the `flex-config` crate — a proc-macro
//! crate cannot export runtime items (see that crate's `group`
//! module and `docs/workflow/config-crate.md`). The former
//! hand-written `Args`/`SwcFlags`/`DottedFlags`/`OptimizerFlags`
//! definitions are deleted; the pipeline consumes these structs
//! (see `merge` for the `MxmlcArgs`-specific layer composition).

pub mod compiler;
pub mod defaults;
pub mod diagnostics;
pub mod dotted;
pub mod invocation;
pub mod merge;
pub mod mxmlc_args;
pub mod optimizer;
pub mod output;
pub mod paths;
pub mod swc_rsl;

use flex_config::group::{FieldMeta, FlexConfigGroup};

/// Metadata for every field of every group, in group order.
#[must_use]
pub fn all_metadata() -> Vec<FieldMeta> {
    let mut out = Vec::new();
    out.extend_from_slice(invocation::Invocation::field_meta());
    out.extend_from_slice(output::OutputTarget::field_meta());
    out.extend_from_slice(diagnostics::Diagnostics::field_meta());
    out.extend_from_slice(paths::Paths::field_meta());
    out.extend_from_slice(compiler::Compiler::field_meta());
    out.extend_from_slice(defaults::MovieDefaults::field_meta());
    out.extend_from_slice(swc_rsl::SwcRsl::field_meta());
    out.extend_from_slice(dotted::DottedExtras::field_meta());
    out.extend_from_slice(optimizer::Optimizer::field_meta());
    out
}

/// Metadata for one field id, when registered.
#[must_use]
pub fn lookup(id: &str) -> Option<FieldMeta> {
    all_metadata().into_iter().find(|entry| entry.id == id)
}
