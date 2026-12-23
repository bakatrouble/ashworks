// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash` — only the decompiler pipeline
//! classes needed for ABC->source. The SWF container port is
//! landing slice by slice (header + byte reader foundation in
//! `swf_header`/`swf_input_stream`); full tag parsing pending.

pub mod abc;
pub mod action;
pub mod amf;
/// App-resources bundle subset (defined at crate root
/// `app_resources`, the shared leaf); re-exported here for
/// the existing path.
pub use crate::app_resources;
/// Base local data trait (defined in `graph::base_local_data`
/// beside the graph engine seams); re-exported here for the
/// existing `flash::base_local_data` path.
pub use crate::graph::base_local_data;
/// Configuration cells (defined in `graph::configuration`
/// beside their graph-engine consumer); re-exported here for
/// the existing `flash::configuration` path.
pub use crate::graph::configuration;
pub mod deobfuscation_listener;
/// End-of-stream exception (defined at crate root
/// `end_of_stream_exception`, the shared leaf); re-exported
/// here for the existing path.
pub use crate::end_of_stream_exception;
pub mod exporters;
/// Final-process local data (defined in
/// `graph::final_process_local_data`); re-exported here for
/// the existing `flash::final_process_local_data` path.
pub use crate::graph::final_process_local_data;
pub mod harman;
pub mod helpers;
pub mod identifiers_deobfuscation;
pub mod importers;
pub mod math;
pub mod packers;
pub mod parse_exception;
pub mod search;
/// Source-generator local data (defined in
/// `graph::source_generator_local_data`); re-exported here
/// for the existing `flash::source_generator_local_data`
/// path.
pub use crate::graph::source_generator_local_data;
/// SWF container model (defined at crate root `swf`, the
/// leaf container layer); re-exported here for the existing
/// `flash::swf` path.
pub use crate::swf;
pub mod swf_abc;
pub mod swf_compression;
pub mod swf_header;
/// SWF input stream (defined at crate root
/// `swf_input_stream`, the leaf stream layer); re-exported
/// here for the existing path.
pub use crate::swf_input_stream;
pub mod swf_open_exception;
pub mod swf_output_stream;
pub mod tags;
pub mod timeline;
pub mod types;
pub mod value_too_large_exception;
pub mod xfl;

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
