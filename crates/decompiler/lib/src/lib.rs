// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ffdec-lib`: lean facade over the FFDec decompiler
//! member crates (`ffdec-swf` container leaf,
//! `ffdec-graph` engine + IR, `ffdec-avm1`/`ffdec-avm2`
//! dialects, `ffdec-xfl` conversion). Re-exports the
//! decompile entry points only; dialect details live
//! in the member crates.
//!
//! LGPL-3.0-or-later (faithful port of JPEXS FFDec
//! `ffdec_lib`, decompiler part only); never linked
//! into compiler crates.

/// Reachable-bodies batch decompile (defined in
/// `ffdec-avm2`).
pub use ffdec_avm2::abc::types::method_body::reachable::decompile_abc_reachable_bodies_parallel;
/// Panic-message hook install/read (defined in
/// `ffdec-avm2`).
pub use ffdec_avm2::abc::types::method_body::{install_panic_message_hook, panic_message};
/// AS3 script export entry (defined in `ffdec-avm2`).
pub use ffdec_avm2::exporters::script::as3_script_exporter::export_action_script;
/// SWF container type (defined in `ffdec-swf`).
pub use ffdec_swf::swf::Swf;
/// XFL export entry + settings/progress surface
/// (defined in `ffdec-xfl`).
pub use ffdec_xfl::xfl::export::{ExportError, export_package_with_progress};
pub use ffdec_xfl::xfl::export_settings::XflExportSettings;
pub use ffdec_xfl::xfl::fla_version::FlaVersion;
pub use ffdec_xfl::xfl::progress::{XflPhase, XflProgressSink};
