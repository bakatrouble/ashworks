// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundles for the vector renderers in
//! `render` (split out for the 400-line layout limit).

use std::collections::HashMap;

use crate::flash::amf::amf3::Amf3Value;

/// Arguments for [`super::render::render_vector`].
pub(super) struct RenderVectorArgs<'a, S1, S2> {
    pub indent_str: &'a str,
    pub new_line: &'a str,
    pub processed: &'a mut Vec<Amf3Value>,
    pub level: i32,
    pub fixed: bool,
    pub type_name: &'a str,
    pub values: &'a [Amf3Value],
    pub add_id: &'a str,
    pub reference_count: &'a HashMap<usize, i32, S1>,
    pub object_alias: &'a HashMap<usize, String, S2>,
}

/// Arguments for [`super::render::render_vector_typed`].
pub(super) struct RenderVectorTypedArgs<'a, S1, S2> {
    pub indent_str: &'a str,
    pub new_line: &'a str,
    pub processed: &'a mut Vec<Amf3Value>,
    pub level: i32,
    pub fixed: bool,
    pub type_name: &'a str,
    pub values: &'a [Amf3Value],
    pub add_id: &'a str,
    pub reference_count: &'a HashMap<usize, i32, S1>,
    pub object_alias: &'a HashMap<usize, String, S2>,
}
