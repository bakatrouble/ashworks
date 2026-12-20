//! `flex-linker`: `flex2.linker.*` + `ConsoleApplication`/`FlexMovie`,
//! `LinkerAPI::link`.
//!
//! [`link`] assembles compiled units into a SWF movie: SWF bytes via
//! the Ruffle `swf` crate, definition lookup via `flex-swc`
//! (`SwcGroup`), framework closure resolution, embedded-asset
//! collection, and an optional ABC merge post-link pass. The
//! surrounding modules own the rest of the link surface: [`movie`]
//! lays out frames/symbols/metadata and emits the movie, [`link_report`]
//! parses/renders/diffs link reports (including why-linked analysis),
//! [`define_dedup`] deduplicates identical `Define*` tags, [`framework`]
//! resolves the framework script closure and version stamp,
//! [`inheritance`] walks class hierarchies, and [`postlink`] merges
//! per-frame ABCs. [`link::minimal_abc_bytes`] remains the fallback
//! ABC for a frame with no compiled code.

pub mod define_dedup;
pub mod framework;
pub mod inheritance;
pub mod link;
pub mod link_report;
pub mod movie;
pub mod postlink;
pub mod resource_bundles;

pub use abc::default_keep_metadata;
pub use define_dedup::{
    dedup_defines, dedup_defines_by_frame, dedup_defines_with_grids, define_content_keys,
};
pub use flex_xfl_compile::{DocumentRegistration, RegistrationRecord, SymbolRegistration};
pub use framework::movie_keep_metadata;
pub use framework::{
    FrameworkClosure, FrameworkError, FrameworkScript, VERSION_STAMP_DEF, VERSION_STAMP_SOURCE,
    is_version_stamp, loader_closure_scripts, loader_frame_claims, referenced_qnames,
    resolve_framework_closure, unit_defines,
};
pub use inheritance::{abc_reference_names, unit_inheritance};
pub use link::{
    AssetError, AssetKind, CollectError, EmbedAsset, EmbedSpec, EmitNode, FlexBootstrap,
    LinkConfig, LinkError, LinkUnit, NoopPostLink, PostLink, PreparedAsset, RslLink,
    append_pool_strings, collect_embed_assets, collect_embed_assets_with_context,
    css_embed_asset_order, cursor_embed_class_name, emission_order, emit_asset_tags,
    emit_asset_tags_with_jobs, finalize_asset_tags, finalize_asset_tags_partitioned,
    format_symbol_class_name, fxg_text_wrapper_names, fxg_top_ids, link, link_console,
    link_flex_movie, link_with_assets, link_with_framework, minimal_abc_bytes, prepare_assets,
    prepare_assets_with_jobs, render_rsls_xml, rsl_abc_bytes, rsl_links_for,
    splice_rsls_into_report, swc_binary_asset_map, swc_contains_entry, symbol_class_order,
};
pub use link_report::{
    LinkReport, LinkReportParseError, REPORT_ALLOW_LIST, ReportFidelity, ReportScript,
    WhyLinkedDelta, WhyLinkedDeltaKind, WhyLinkedEntry, WhyLinkedPackage, WhyLinkedPackageDelta,
    WhyLinkedReport, WhyLinkedRoot, WhyLinkedRootDelta, WhyLinkedScriptDelta, WhyStep,
    analyze_why_linked, canonicalize_link_report, diff_why_linked, escape_xml, first_divergence,
    fold_qname, framework_script_report, is_link_id, is_reportable_dep, normalize_link_report,
    parse_link_report, qualify_bare_id, render_link_report, render_why_linked,
    render_why_linked_delta, report_def_name, report_location_name, resolve_bare_pair, simple_name,
    split_inheritance, unit_script_report,
};
pub use movie::registration::RegistrationOutputs;
pub use movie::{
    DEFAULT_SCRIPT_RECURSION_LIMIT, DEFAULT_SCRIPT_TIME_LIMIT, DEFAULT_SWF_VERSION,
    FLEX_BUILD_NUMBER, FLEX_MAJOR_VERSION, FLEX_MINOR_VERSION, FLEX_PRODUCT_EDITION,
    FLEX_PRODUCT_ID, FlexExport, FlexFrame, FlexMovieConfig, FlexMovieSpec, FlexSymbol,
    NO_PASSWORD, current_metadata_date, current_product_date, debug_id, emit_movie, frame_abc_name,
    frame_label_for_class, frame_label_for_dotted, metadata_xml,
};
pub use postlink::AbcMergePostLink;
pub use resource_bundles::{is_resource_bundle_id, resource_bundle_id, resource_bundle_names};
