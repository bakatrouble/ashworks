//! `flex-linker`: `flex2.linker.*` + `ConsoleApplication`/`FlexMovie`,
//! `LinkerAPI::link`.
//!
//! Spike: [`link`] wires a stub link — SWF bytes via Ruffle `swf` 0.4,
//! definition lookup via `flex-swc` (`SwcGroup`), placeholder ABC via
//! [`link::minimal_abc_bytes`] — producing a loadable SWF for one minimal
//! fixture (see `link::tests::stub_link_produces_loadable_swf`).

/// Crate identifier, mirroring the Java package family it ports.
pub const CRATE_NAME: &str = "flex-linker";

pub mod define_dedup;
pub mod framework;
pub mod inheritance;
pub mod link;
pub mod link_report;
pub mod movie;
pub mod postlink;
pub mod resource_bundles;
pub mod swf_parity;

pub use abc::default_keep_metadata;
pub use define_dedup::dedup_defines;
pub use framework::{
    is_version_stamp, loader_closure_scripts, loader_frame_claims, referenced_qnames,
    resolve_framework_closure, unit_defines, FrameworkClosure, FrameworkError, FrameworkScript,
    VERSION_STAMP_DEF, VERSION_STAMP_SOURCE,
};
pub use inheritance::{abc_reference_names, unit_inheritance};
pub use link::{
    append_pool_strings, collect_embed_assets, cursor_embed_class_name, emit_asset_tags,
    finalize_asset_tags, format_symbol_class_name, link, link_console, link_flex_movie,
    link_with_assets, link_with_framework, minimal_abc_bytes, prepare_assets, render_rsls_xml,
    rsl_abc_bytes, rsl_links_for, splice_rsls_into_report, swc_binary_asset_map,
    symbol_class_order, AssetError, AssetKind, CollectError, EmbedAsset, EmbedSpec, FlexBootstrap,
    LinkConfig, LinkError, LinkUnit, NoopPostLink, PostLink, PreparedAsset, RslLink,
};
pub use link_report::{
    canonicalize_link_report, escape_xml, first_divergence, fold_qname, framework_script_report,
    is_link_id, is_reportable_dep, normalize_link_report, qualify_bare_id, render_link_report,
    report_def_name, resolve_bare_pair, simple_name, split_inheritance, unit_script_report,
    LinkReport, ReportFidelity, ReportScript, REPORT_ALLOW_LIST,
};
pub use movie::{
    current_metadata_date, current_product_date, emit_movie, frame_label_for_class,
    frame_label_for_dotted, metadata_xml, FlexExport, FlexFrame, FlexMovieConfig, FlexMovieSpec,
    FlexSymbol, DEFAULT_SCRIPT_RECURSION_LIMIT, DEFAULT_SCRIPT_TIME_LIMIT, DEFAULT_SWF_VERSION,
    FLEX_BUILD_NUMBER, FLEX_MAJOR_VERSION, FLEX_MINOR_VERSION, FLEX_PRODUCT_EDITION,
    FLEX_PRODUCT_ID, NO_PASSWORD,
};
pub use postlink::AbcMergePostLink;
pub use resource_bundles::{is_resource_bundle_id, resource_bundle_id, resource_bundle_names};
pub use swf_parity::{compare_swf, ParityAllowEntry, SwfParity, SWF_PARITY_ALLOW_LIST};

/// Placeholder entry point for the future linker.
#[must_use]
pub fn stub() -> &'static str {
    CRATE_NAME
}
