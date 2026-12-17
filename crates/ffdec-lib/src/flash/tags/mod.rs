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
pub mod character_set_tag;
pub mod csm_settings_tag;
pub mod debug_id_tag;
pub mod define_binary_data_tag;
pub mod define_bits_jpeg2_tag;
pub mod define_bits_jpeg3_tag;
pub mod define_bits_jpeg4_tag;
pub mod define_bits_lossless2_tag;
pub mod define_bits_lossless_tag;
pub mod define_bits_tag;
pub mod define_button_cxform_tag;
pub mod define_button_sound_tag;
pub mod define_font_align_zones_tag;
pub mod define_font_info2_tag;
pub mod define_font_name_tag;
pub mod define_scaling_grid_tag;
pub mod define_scene_and_frame_label_data_tag;
pub mod define_sound_tag;
pub mod define_video_stream_tag;
pub mod define_video_tag;
pub mod do_abc2_tag;
pub mod do_abc_tag;
pub mod do_action_tag;
pub mod do_init_action_tag;
pub mod enable_debugger_tag;
pub mod enable_telemetry_tag;
pub mod end_tag;
pub mod export_assets_tag;
pub mod file_attributes_tag;
pub mod font_ref_tag;
pub mod frame_label_tag;
pub mod free_all_tag;
pub mod free_character_tag;
pub mod gen_command_tag;
pub mod import_assets2_tag;
pub mod import_assets_tag;
pub mod jpeg_tables_tag;
pub mod metadata_tag;
pub mod name_character_tag;
pub mod paths_are_post_script_tag;
pub mod place_image_private_tag;
pub mod product_info_tag;
pub mod protect_tag;
pub mod remove_object2_tag;
pub mod remove_object_tag;
pub mod resolve_helpers;
pub mod resolve_tag;
pub mod resolve_tag_match;
pub mod resolved_tag;
pub mod script_limits_tag;
pub mod serial_number_tag;
pub mod set_background_color_tag;
pub mod set_tab_index_tag;
pub mod show_frame_tag;
pub mod sound_stream_block_tag;
pub mod sound_stream_head2_tag;
pub mod sound_stream_head_tag;
pub mod start_sound2_tag;
pub mod start_sound_tag;
pub mod symbol_class_tag;
pub mod sync_frame_tag;
pub mod tag;
pub mod tag_stub;
pub mod unknown_tag;
pub mod video_frame_tag;
