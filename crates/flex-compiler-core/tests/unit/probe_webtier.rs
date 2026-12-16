//! `webtier-api-probe` adaptation (compiler-core surface):
//! `WebTierAPI.getCompilers` array order
//! (`WebTierAPI.java:255-301`: `{asc, mxmlc, abc, fxg, prop, css}`)
//! and `WebTierAPI.getSourcePathMimeTypes`
//! (`WebTierAPI.java:346-349`: `{AS, MXML, FXG}`, constants in
//! `MimeMappings.java:29-34`).
//!
//! The probe's remaining arms — `optimize` stream rewriting, the
//! transcoder factory list, `checkSupportedTargetMimeType` and the
//! `compile` entry point — live in `flex-linker`/`flex-media`/
//! `mxmlc-cli` (asserted in their probe tests) or have no Rust
//! equivalent (recorded in `docs/workflow/probe-adaptation.md`,
//! util slice).

use flex_compiler_core::{CompilerSlot, SourcePath, mime};

#[test]
fn compiler_slots_follow_webtier_get_compilers_order() {
    assert_eq!(
        CompilerSlot::ORDER,
        [
            CompilerSlot::Asc,
            CompilerSlot::Mxml,
            CompilerSlot::Abc,
            CompilerSlot::Fxg,
            CompilerSlot::I18n,
            CompilerSlot::Css,
        ]
    );
    // Each slot's served MIME type, in the same order
    // (`MimeMappings.java:29-34` values).
    let mimes: Vec<&str> = CompilerSlot::ORDER.iter().map(CompilerSlot::mime).collect();
    assert_eq!(
        mimes,
        vec![
            mime::AS,
            mime::MXML,
            mime::ABC,
            mime::FXG,
            mime::PROPERTIES,
            mime::CSS,
        ]
    );
    assert_eq!(mime::AS, "text/as");
    assert_eq!(mime::MXML, "text/mxml");
    assert_eq!(mime::ABC, "application/x-actionscript-bytecode");
    assert_eq!(mime::FXG, "text/fxg");
    assert_eq!(mime::PROPERTIES, "text/properties");
    assert_eq!(mime::CSS, "text/css");
}

#[test]
fn source_path_default_mimes_are_webtier_source_path_set() {
    // `getSourcePathMimeTypes()` = {AS, MXML, FXG} — no CSS, no ABC.
    assert_eq!(
        SourcePath::default_mime_types(),
        vec![
            mime::AS.to_string(),
            mime::MXML.to_string(),
            mime::FXG.to_string(),
        ]
    );
    assert_eq!(
        SourcePath::default().mime_types,
        SourcePath::default_mime_types()
    );
}
