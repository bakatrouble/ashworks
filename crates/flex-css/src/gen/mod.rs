//! CSS codegen: hand-rolled ActionScript emitters ported from the four
//! `flex2.compiler.css` Velocity templates (`StyleDef.vm`, `StyleModule.vm`,
//! `StyleLibrary.vm`, `FontFaceRules.vm`).
//!
//! Decision record: `docs/workflow/spike-templates.md` — hand-rolled emitters
//! over typed IR structs, no template engine. Each emitter owns its bytes via
//! explicit `Emitter` calls; Velocity's incidental blank lines are **not**
//! reproduced, only the semantic content and statement order.
//!
//! FLEX-284: the emitters now build genco-as3 `Tokens` (structured items +
//! `quote!` templates, [`emit`] module) and render once; the old `String`
//! emitter is deleted. Remaining carrier text (`StylePropIr.value` AS
//! fragments, parsed by embed/import collection) interpolates as raw
//! tokens; see the inventory in `docs/workflow/mxml-gencode.md`.
//!
//! Java mapping: `StyleModule.extractStyles` grouping is reused through
//! [`crate::group_by_subject`]; [`build_style_defs`] turns those buckets into
//! [`StyleDefIr`]s (Flex 4 advanced vs Flex 3 legacy shapes mirror the two
//! `StyleDef` constructors); `StyleDef.extractProperties` becomes
//! dehyphenized [`StylePropIr`]s with `*Effect` splitting;
//! `ClassReference("…")` values become [`ImportIr`]s; `Embed(…)` values become
//! [`EmbedIr`]s (`AtEmbed` parity, first-seen order).
//!
//! Deliberate deviations from `mxmlc` output:
//!
//! - `@Embed` attribute order follows the CSS argument order; Java iterates a
//!   `HashMap` (unspecified).
//! - `AtEmbed` prop names are positional (`_embed_css_{n}` in first-seen
//!   order); Java mangles source+values into the name. The `[Embed(…)]`
//!   attribute payloads carry the same keys/values.
//! - Namespace-qualified type selectors (`mx|Button`) emit with the local
//!   type name (`Button`); Java resolves through `NameMappings` to a
//!   qualified ActionScript class name, which needs the compiler's namespace
//!   table (out of scope for this crate).
//! - `embedText` line mappings are recorded as [`LineMapping`]s (permanent vs
//!   compile-only chosen at the call site, per spike-templates rule (b)).
//!   Only `StyleModule.vm` / `StyleLibrary.vm` use `embedText`; `StyleDef.vm`
//!   interpolates values without mappings, as in the template.

mod def_class;
mod defs;
mod defs_advanced;
mod embeds;
mod emit;
mod font_embeds;
mod font_hash;
mod ir;
mod library;
mod media_list;
mod module;
mod subjects;

pub use def_class::emit_style_def_class;
pub use defs::build_style_defs;
pub use embeds::{
    absolute_parent_dir, collect_embeds, collect_embeds_from_sheet, collect_imports,
    font_face_embeds, font_face_embeds_with_path,
};
pub use emit::{CodegenOptions, EmitOutput, LineMapping};
pub use ir::{
    AdvancedDeclIr, DeclBlockIr, EmbedIr, ImportIr, SelectorNodeIr, StyleDefIr, StylePropIr,
    create_type_name, dehyphenize, source_ordered_props,
};
pub use library::{emit_font_face_rules, emit_style_library};
pub use media_list::escape_media_list;
pub use module::emit_style_module;
pub use subjects::qualify_sheet;
