// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundle for
//! `timeline::symbol_instance_element` (split out for
//! the 400-line layout limit).

use ash_xfl::InstanceColor;

use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::clip_actions::ClipActions;
use crate::flash::types::matrix::Matrix;

use crate::flash::xfl::converter::context::Converter;

/// Arguments for [`super::symbol_instance_element`].
pub struct SymbolInstanceElementArgs<'a, 'b> {
    pub converter: &'a mut Converter<'b>,
    pub character_id: i32,
    pub tag: &'a ResolvedTag,
    pub name: Option<&'a str>,
    pub matrix: Option<&'a Matrix>,
    pub color: Option<InstanceColor>,
    pub cache_as_bitmap: bool,
    pub blend_mode: i32,
    pub filters: Vec<ash_xfl::FilterEntry>,
    pub is_visible: bool,
    pub small: bool,
    pub clip_actions: Option<&'a ClipActions>,
}
