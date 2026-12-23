// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash` — only the decompiler pipeline
//! classes needed for ABC->source. The SWF container port is
//! landing slice by slice (header + byte reader foundation in
//! `swf_header`/`swf_input_stream`); full tag parsing pending.

/// App-resources bundle subset (defined at crate root
/// `app_resources`, the shared leaf); re-exported here for
/// the existing path.
pub use crate::app_resources;
/// End-of-stream exception (defined at crate root
/// `end_of_stream_exception`, the shared leaf); re-exported
/// here for the existing path.
pub use crate::end_of_stream_exception;
/// Base local data trait (defined in `graph::base_local_data`
/// beside the graph engine seams); re-exported here for the
/// existing `flash::base_local_data` path.
pub use crate::graph::base_local_data;
/// Configuration cells (defined in `graph::configuration`
/// beside their graph-engine consumer); re-exported here for
/// the existing `flash::configuration` path.
pub use crate::graph::configuration;
/// AS1/AS2 dialect (defined in `ffdec-avm1`);
/// re-exported here for the existing path.
pub use ffdec_avm1::action;
/// AVM2 dialect (defined in `ffdec-avm2`); re-exported
/// here for the existing path.
pub use ffdec_avm2::abc;
/// Deobfuscation listener trait (defined in
/// `ffdec-graph`); re-exported here for the existing path.
pub use ffdec_graph::deobfuscation_listener;
/// AMF data (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::amf;
pub mod exporters;
/// Final-process local data (defined in
/// `graph::final_process_local_data`); re-exported here for
/// the existing `flash::final_process_local_data` path.
pub use crate::graph::final_process_local_data;
/// Harman packer (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::harman;
/// Writer-side helper re-exports (definitions in
/// `ffdec-swf::helpers`, `ffdec-graph`, and `numconv`);
/// kept here for the existing `flash::helpers::` paths.
pub mod helpers {
    pub use crate::graph::hilight;
    pub use crate::numconv::byte_array_range;
    pub use crate::numconv::byte_hex::byte_to_hex;
    pub use crate::numconv::utf8_codec;
    pub use ffdec_graph::swf_decompiler_plugin;
    pub use ffdec_swf::helpers::code_formatting;
    pub use ffdec_swf::helpers::get_next_id;
    pub use ffdec_swf::helpers::jpeg_fixer;
    pub use ffdec_swf::helpers::md5_crypt;
}
/// Identifier renaming (defined in `ffdec-avm2`);
/// re-exported here for the existing path.
pub use ffdec_avm2::identifiers_deobfuscation;
/// AMF importer (defined in `ffdec_swf::amf_importer`,
/// the leaf container crate); re-exported here for
/// the existing `flash::importers::amf` path.
pub mod importers {
    pub use ffdec_swf::amf_importer as amf;
}
/// Source-generator local data (defined in
/// `graph::source_generator_local_data`); re-exported here
/// for the existing `flash::source_generator_local_data`
/// path.
pub use crate::graph::source_generator_local_data;
/// SWF container model (defined at crate root `swf`, the
/// leaf container layer); re-exported here for the existing
/// `flash::swf` path.
pub use crate::swf;
/// SWF input stream (defined at crate root
/// `swf_input_stream`, the leaf stream layer); re-exported
/// here for the existing path.
pub use crate::swf_input_stream;
/// Search helpers (defined in `ffdec-avm2`); re-exported
/// here for the existing path.
pub use ffdec_avm2::search;
/// `Swf` ABC convenience trait (defined in
/// `ffdec-avm2::swf_abc`); re-exported here for the
/// existing path.
pub use ffdec_avm2::swf_abc;
/// Math shapes (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::math;
/// Packer registry (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::packers;
/// Parse exception (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::parse_exception;
/// SWF compression (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::swf_compression;
/// SWF header (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::swf_header;
/// SWF open exception (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::swf_open_exception;
/// SWF output stream (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::swf_output_stream;
/// Resolved tags (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::tags;
/// Timeline (defined in `ffdec-swf`); re-exported here
/// for the existing path.
pub use ffdec_swf::timeline;
/// SWF data types (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::types;
/// Value-too-large exception (defined in `ffdec-swf`);
/// re-exported here for the existing path.
pub use ffdec_swf::value_too_large_exception;
/// XFL conversion (defined in `ffdec-xfl`); re-exported
/// here for the existing path.
pub use ffdec_xfl::xfl;

use std::collections::HashSet;

/// ECMA/script value used by graph simplification
/// (`GraphTargetDialect.valToItem`, `GraphTargetItem.getResult`).
/// Defined in `graph::eval_value` (the graph engine owns the
/// eval value so `graph/` needs no `flash::` import for it);
/// re-exported here for the existing `flash::EcmaValue` path.
pub use crate::graph::eval_value::EcmaValue;

/// ECMA eval helpers (`com.jpexs.decompiler.flash.ecma`), defined
/// in `graph::ecma` beside [`EcmaValue`]; re-exported here for
/// the existing `flash::ecma` path.
pub use crate::graph::ecma;

/// The set of used deobfuscations (`Set<String> usedDeobfuscations`).
pub type UsedDeobfuscations = HashSet<String>;
