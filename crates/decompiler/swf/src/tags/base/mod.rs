// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.tags.base`
//! (tag kind marker interfaces). Concrete base
//! tag classes land with their tag slices.

pub mod alone_tag;
pub mod binary_data_interface;
pub mod character_id_tag;
pub mod character_modifier;
pub mod character_tag;
pub mod depth_tag;
pub mod font_info_tag;
pub mod has_separate_alpha_channel;
pub mod image_tag;
pub mod import_tag;
pub mod morph_shape_tag;
pub mod packed_binary_data;
pub mod password_tag;
pub mod place_object_type_tag;
pub mod remove_tag;
pub mod sound_stream_head_type_tag;
pub mod start_sound_base;
pub mod symbol_class_type_tag;
