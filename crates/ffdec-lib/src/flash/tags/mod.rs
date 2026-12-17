// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.tags`
//! (tag model). The reflective
//! `readData`/`getData` serialization machinery
//! and the 175 concrete tag classes land in later
//! slices; this module starts with the `Tag` data
//! core and the unresolved-stub representation
//! `SWFInputStream.readTag` produces.

pub mod abc_container_tag;
pub mod base;
pub mod define_binary_data_tag;
pub mod define_scaling_grid_tag;
pub mod do_abc2_tag;
pub mod do_abc_tag;
pub mod enable_debugger_tag;
pub mod end_tag;
pub mod file_attributes_tag;
pub mod font_ref_tag;
pub mod frame_label_tag;
pub mod free_all_tag;
pub mod free_character_tag;
pub mod gen_command_tag;
pub mod jpeg_tables_tag;
pub mod name_character_tag;
pub mod paths_are_post_script_tag;
pub mod protect_tag;
pub mod remove_object2_tag;
pub mod remove_object_tag;
pub mod resolve_tag;
pub mod script_limits_tag;
pub mod set_background_color_tag;
pub mod show_frame_tag;
pub mod sync_frame_tag;
pub mod tag;
pub mod tag_stub;
pub mod unknown_tag;
