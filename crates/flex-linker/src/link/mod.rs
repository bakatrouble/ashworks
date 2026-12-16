//! Stub link spike: `flex2.linker.LinkerAPI` + `SimpleMovie` / `FlexMovie` /
//! `ConsoleApplication` order, over Ruffle `swf` 0.4 + `flex-swc` lookup +
//! placeholder ABC.
//!
//! Java map:
//!
//! - `LinkerAPI.link(units, postLink, config) -> Movie` → [`link`] (single
//!   frame, `SimpleMovie` order) with `FlexMovie`-style `root_class`
//!   `:` → `.` folding ([`format_symbol_class_name`]).
//! - `LinkerAPI.linkConsole(...)` → [`link_console`] (ABC list, main last,
//!   mirrors `ConsoleApplication.generate` topo-sort, internal sources
//!   skipped — here: units whose name starts with `internal:`).
//! - `SimpleMovie.exportUnitOnFrame` → per-unit `DoABC2` on the frame
//!   (entry-point or `!lazy` → eager flags `0`, else `LAZY_INITIALIZE`);
//!   asset fonts/`Define*` tags via [`link_with_assets`] + [`EmbedAsset`]
//!   (mirrors the `AssetInfo` map: `frame.addSymbol` / `addExport`).
//! - `FlexMovie.prelink` multi-frame / `DependencyWalker` full dep kinds
//!   (`inheritance/signature/namespace/expression`) → gap: only
//!   `inherits` edges are topo-sorted; `references` are only checked for
//!   defined-ness (unit defs or [`flex_swc::SwcGroup`], first-SWC-wins).
//! - `flex2.tools.PreLink` (FlexInit/SystemManager gen) and `PostLink`
//!   (optimizer/version stamps/RSL/FRM wiring/font snapshot) → [`PostLink`]
//!   hook, [`NoopPostLink`] by default; real passes are gaps.
//!
//! The output is a loadable SWF: header + `FileAttributes` (SWF8+, AS3 bit
//! for v9+), `SetBackgroundColor`, `ProductInfo` (Apache Flex id 3, edition
//! `NO_EDITION` 6 — mirrors `SimpleMovie` ctor), asset `Define*` tags +
//! `DefineScalingGrid` where needed, `SymbolClass` for the root class and
//! every embed, one `DoABC2` per exported unit, `ShowFrame`. Verified by
//! re-parsing through `flex-swf` (`roundtrip_bytes`).

mod collect;
mod console;
mod emit;
mod emit_par;
mod finalize;
mod flex_movie;
mod inner;
mod java_hash;
mod prepare;
mod prepare_par;
mod prepare_partition;
mod rsl;
mod sprites;
mod topo;
mod traverse;
mod types;

pub use collect::{
    CollectError, EmbedSpec, collect_embed_assets, collect_embed_assets_with_context,
    fxg_text_wrapper_names,
};
pub use console::link_console;
pub use emit::{emit_asset_tags, link_with_assets, link_with_framework};
pub use emit_par::emit_asset_tags_with_jobs;
pub use finalize::{
    css_embed_asset_order, cursor_embed_class_name, finalize_asset_tags,
    finalize_asset_tags_partitioned, fxg_top_ids, swc_binary_asset_map, swc_contains_entry,
    symbol_class_emit_order, symbol_class_emit_walk, symbol_class_order,
};
pub use flex_movie::{FlexBootstrap, link_flex_movie};
pub use java_hash::JavaHashSet;
pub use prepare::{PreparedAsset, asset_tag_hint, prepare_assets, prepare_assets_with_jobs};
pub use rsl::{
    RslLink, append_pool_strings, render_rsls_xml, rsl_abc_bytes, rsl_links_for,
    splice_rsls_into_report,
};
pub use topo::{link, unresolved_symbols, unresolved_symbols_with_framework};
pub use traverse::{EmitNode, emission_order, java_bucket_emission_order};
pub use types::{
    AssetError, AssetKind, DEFAULT_BACKGROUND, DEFAULT_FRAME_RATE, DEFAULT_STAGE_HEIGHT,
    DEFAULT_STAGE_WIDTH, EmbedAsset, LinkConfig, LinkError, LinkUnit, NoopPostLink, PostLink,
    format_symbol_class_name, minimal_abc_bytes,
};
