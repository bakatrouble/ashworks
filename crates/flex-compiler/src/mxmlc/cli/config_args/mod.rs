//! `mxmlc` setting definitions (FLEX-152 slices 2 + 3a): the
//! single home for every `mxmlc`-only flag definition, as
//! `#[derive(FlexConfig)]` config groups flattened into
//! [`mxmlc_args::MxmlcArgs`]. The groups whose fields are
//! identical in `mxmlc` and `compc` (invocation tokens, output
//! core, structured diagnostics) live in the shared
//! `flex_config::defs` module and are consumed from there; the
//! divergent groups (`Paths`, `Compiler`, `SwcRsl`) and the
//! `mxmlc`-only groups (`MovieDefaults`, `DottedExtras`,
//! `Optimizer`, plus the remainders here) stay in this consumer
//! — see `docs/workflow/config-crate.md` for the split table with
//! Java citations. The derive (`flex-config-derive`) generates
//! the clap, serde/TOML, and merge/env surfaces from these
//! definitions; the generic runtime they generate against
//! (`FlexConfigGroup`, field metadata, argv normalization) lives
//! in the `flex-config` crate — a proc-macro crate cannot export
//! runtime items (see that crate's `group` module and
//! `docs/workflow/config-crate.md`). The former hand-written
//! `Args`/`SwcFlags`/`DottedFlags`/`OptimizerFlags` definitions
//! are deleted; the pipeline consumes these structs (see `merge`
//! for the `MxmlcArgs`-specific layer composition).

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
use flex_config::option_def::OptionDef;

/// Metadata for every field of every group (`flex_config::defs`
/// groups included here so the coherence test sees the whole
/// `mxmlc` surface exactly once).
#[must_use]
pub fn all_metadata() -> Vec<FieldMeta> {
    let mut out = Vec::new();
    out.extend_from_slice(invocation::Invocation::field_meta());
    out.extend_from_slice(flex_config::defs::InvocationTokens::field_meta());
    out.extend_from_slice(flex_config::defs::OutputFile::field_meta());
    out.extend_from_slice(flex_config::defs::TargetPlayer::field_meta());
    out.extend_from_slice(output::OutputExtras::field_meta());
    out.extend_from_slice(flex_config::defs::Diagnostics::field_meta());
    out.extend_from_slice(diagnostics::DiagnosticsExtras::field_meta());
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

/// Option-table rows for every field of every group (FLEX-310;
/// same composition as [`all_metadata`]).
#[must_use]
pub fn all_option_defs() -> Vec<OptionDef> {
    let mut out = Vec::new();
    out.extend_from_slice(invocation::Invocation::option_defs());
    out.extend_from_slice(flex_config::defs::InvocationTokens::option_defs());
    out.extend_from_slice(flex_config::defs::OutputFile::option_defs());
    out.extend_from_slice(flex_config::defs::TargetPlayer::option_defs());
    out.extend_from_slice(output::OutputExtras::option_defs());
    out.extend_from_slice(flex_config::defs::Diagnostics::option_defs());
    out.extend_from_slice(diagnostics::DiagnosticsExtras::option_defs());
    out.extend_from_slice(paths::Paths::option_defs());
    out.extend_from_slice(compiler::Compiler::option_defs());
    out.extend_from_slice(defaults::MovieDefaults::option_defs());
    out.extend_from_slice(swc_rsl::SwcRsl::option_defs());
    out.extend_from_slice(dotted::DottedExtras::option_defs());
    out.extend_from_slice(optimizer::Optimizer::option_defs());
    out
}
