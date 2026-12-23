// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.abc.avm2` (decompiler
//! pipeline; see the file map).

pub mod avm2_code;
/// AVM2 constant-pool adapter (defined in
/// `graph::avm2_constant_pool` as graph-layer data);
/// re-exported here for the existing `avm2::` path.
pub use crate::graph::avm2_constant_pool;
pub mod avm2_deobfuscation;
pub mod avm2_final_process_local_data;
pub mod avm2_runtime;
pub mod avm2_runtime_info;
pub mod code_stats;
/// Conversion exception (defined in
/// `graph::convert_exception`); re-exported here.
pub use crate::graph::convert_exception;
pub mod deobfuscation;
pub mod exceptions;
pub mod graph;
pub mod instructions;
pub mod local_data_area;
/// Number-format context (defined in
/// `graph::avm2_instructions::number_context` with the
/// instruction data layer); re-exported here for the
/// existing `avm2::number_context` path.
pub use crate::graph::avm2_instructions::number_context;
/// AVM2 item model (defined in `graph::avm2_model`, the
/// graph-layer item data); re-exported here for the existing
/// `avm2::model` path.
pub use crate::graph::avm2_model as model;
pub mod parser;
