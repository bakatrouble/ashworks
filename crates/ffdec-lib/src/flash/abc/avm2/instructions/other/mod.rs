// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.abc.avm2.instructions.other`
//! root behaviors. SetProperty/SetSlot/InitProperty/
//! SetGlobalSlot land in the following slice (the
//! `handleSetProperty`/`handleSetSlot` machinery).

pub mod bkpt_ins;
pub mod bkpt_line_ins;
pub mod delete_property_ins;
pub mod find_def_ins;
pub mod find_property_ins;
pub mod find_property_strict_ins;
pub mod get_descendants_ins;
pub mod get_global_scope_ins;
pub mod get_global_slot_ins;
pub mod get_lex_ins;
pub mod get_outer_scope_ins;
pub mod get_property_ins;
pub mod get_scope_object_ins;
pub mod get_slot_ins;
pub mod get_super_ins;
pub mod has_next2_ins;
pub mod has_next_ins;
pub mod in_ins;
pub mod label_ins;
pub mod next_name_ins;
pub mod next_value_ins;
pub mod nop_ins;
pub mod return_value_ins;
pub mod return_void_ins;
pub mod set_super_ins;
pub mod throw_ins;
pub mod timestamp_ins;
