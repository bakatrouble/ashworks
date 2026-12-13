//! XFL timeline-generator seam (facade only — no adapter behavior yet).
//!
//! Decision (timeline-integration-spec §9): flex-compiler-core depends
//! on flex-xfl DIRECTLY (workspace edge, acyclic — flex-xfl depends only
//! on roxmltree/zip/thiserror), not via flex-media re-exports. flex-media
//! keeps owning the lowering seam (`TimelineGenerator` injection,
//! `Lowerer::timeline_classes()`); this module is the payload adapter's
//! home and re-exports the flex-xfl types the adapter consumes.
//!
//! Payload follow-up (spec §4 steps 1-3, §8.2/§8.4): open the package
//! (`XflPackage::open` + `resolve_symbols`), construct the media
//! `Lowerer` with a closure calling
//! `crate::abc_emit::emit_timeline_class` (and the future document
//! variant), and hand `defs()` + `timeline_classes()` to linker staging.
//! The document-variant request shape (`TimelineIdentity::Document`
//! carrying `<pkg>_fla`, `TimelineRequest.instance_slots`, and
//! `lower_document_with_package_and_generator`) is flex-media writer
//! work pinned in spec §8.3/§8.4 — not implemented here.

pub use flex_xfl::{DomDocument, SymbolItem, XflError, XflPackage};
