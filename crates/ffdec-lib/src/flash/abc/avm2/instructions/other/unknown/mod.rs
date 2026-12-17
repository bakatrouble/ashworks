// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.abc.avm2.instructions.other.unknown`
//! (undocumented opcodes; verify/counts only upstream).

pub mod abs_jump_ins;
pub mod add_d_ins;
pub mod alloc_ins;
pub mod call_interface_ins;
pub mod call_super_id_ins;
pub mod code_gen_op_ins;
pub mod concat_ins;
pub mod decode_ins;
pub mod del_descendants_ins;
pub mod delete_property_late_ins;
pub mod double_to_atom_ins;
pub mod find_prop_global_ins;
pub mod find_prop_global_strict_ins;
pub mod get_property_late_ins;
pub mod invalid_ins;
pub mod mark_ins;
pub mod prologue_ins;
pub mod push_constant_ins;
pub mod send_enter_ins;
pub mod set_property_late_ins;
pub mod sweep_ins;
pub mod verify_op_ins;
pub mod verify_pass_ins;
pub mod wb_ins;
