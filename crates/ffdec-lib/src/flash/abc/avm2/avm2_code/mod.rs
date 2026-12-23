// SPDX-License-Identifier: LGPL-3.0-or-later
//! AVM2 code behavior layer: the execute/to-source loops,
//! declaration injection and graph-target item conversion
//! over the `Avm2Code` data type (defined in
//! `graph::avm2_code` with the instruction data layer).

pub mod declaration_handler_inputs;
pub mod dup;
pub use dup::Avm2CodeDupExt;
pub use execute::Avm2CodeExecuteExt;
pub use remove_traps::Avm2CodeRemoveTrapsExt;
pub use stats::Avm2CodeStatsExt;
pub use to_graph_target_items::Avm2CodeToGraphExt;
pub use to_source_output::Avm2CodeToSourceExt;
pub mod execute;
pub mod inject_declare_ir;
pub mod inject_declare_type;
pub mod inject_handlers_ir;
pub mod inject_ir;
pub mod inject_ir_begin;
pub mod inject_ir_decl;
pub mod inject_ir_snap;
pub mod kill_segment;
pub mod new_function_name;
pub mod promote_loop_steps;
pub mod remove_traps;
pub use crate::graph::avm2_code::reserved_loc;
pub mod stats;
pub mod to_graph_ir_finish;
pub mod to_graph_ir_finishing;
pub mod to_graph_ir_promote;
pub mod to_graph_ir_promote_loop;
pub mod to_graph_ir_promote_scan;
pub mod to_graph_target_items;
pub mod to_graph_target_items_init;
pub mod to_graph_target_items_phases;
pub mod to_source_output;
pub use crate::graph::avm2_code::trait_asm;

/// Instruction list with address bookkeeping (Java
/// `AVM2Code` core; defined in `graph::avm2_code`);
/// re-exported here for the existing `avm2_code::` path.
pub use crate::graph::avm2_code::Avm2Code;
pub use crate::graph::avm2_code::TO_SOURCE_LIMIT;
/// Data submodules (defined in `graph::avm2_code`);
/// re-exported here for the existing `avm2_code::` paths.
pub use crate::graph::avm2_code::asm_source;
pub use crate::graph::avm2_code::byte_code_reader;
pub use crate::graph::avm2_code::debug_file_line;
pub use crate::graph::avm2_code::decode;
pub use crate::graph::avm2_code::method_asm;
pub use crate::graph::avm2_code::offset_edit;
pub use crate::graph::avm2_code::offset_updater;
pub use crate::graph::avm2_code::reachable_ips;
pub use crate::graph::avm2_code::remove_instructions;
pub use crate::graph::avm2_code::to_graph_target_items_inputs;
pub use crate::graph::avm2_code::visit_code;
pub(crate) use crate::graph::avm2_code::{adr2pos_of, end_offset_of};
