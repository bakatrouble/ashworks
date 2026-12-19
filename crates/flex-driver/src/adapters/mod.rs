//! Sub-compiler adapters hosted in `flex-driver` (FLEX-289):
//! FXG, i18n (resource bundles), SWC passthrough, and the XFL
//! adapter. The ASC/MXML/CSS language adapters and their
//! shared generated-code helpers moved to `flex-as3`
//! (`flex_as3::adapters`); the shared generate tail lives in
//! `flex_as3::asc_lower`. Each adapter here is a
//! [`flex_resolve::api::SubCompiler`] in the matching
//! [`flex_resolve::CompilerSlot`].

pub use flex_prelink::report;
pub(crate) use flex_resolve::adapter_support::{ParseMemo, fail, file_stem, memo_text_key};
pub(crate) use flex_resolve::sanitize_ident;

mod fxg;
mod fxg_generate;
mod fxg_images;
mod i18n;
mod parse1_twophase;
mod swc;
pub mod xfl;

pub use flex_as3::asc_lower::{lower_asc_program, lower_full, rewrite_program};
pub use fxg::FxgAdapter;
pub use i18n::{
    I18nAdapter, PropEntry, PropValue, bundle_class_name, bundle_package, bundle_short_name,
    emit_bundle_source, emit_bundle_source_typed, escape_as_string, parse_properties,
    parse_properties_detailed,
};
pub use swc::{SwcAdapter, load_bytes};
