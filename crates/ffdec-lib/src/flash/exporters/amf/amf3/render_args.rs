// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundles for the vector renderers in
//! `render` (split out for the 400-line layout limit).

use std::collections::HashMap;

use crate::flash::amf::amf3::Amf3Value;

/// Arguments for [`super::render::render_vector`].
pub(super) struct RenderVectorArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, S1, S2> {
    pub indent_str: &'a1 str,
    pub new_line: &'a2 str,
    pub processed: &'a3 mut Vec<Amf3Value>,
    pub level: i32,
    pub fixed: bool,
    pub type_name: &'a4 str,
    pub values: &'a5 [Amf3Value],
    pub add_id: &'a6 str,
    pub reference_count: &'a7 HashMap<usize, i32, S1>,
    pub object_alias: &'a8 HashMap<usize, String, S2>,
}

/// Arguments for [`super::render::render_vector_typed`].
pub(super) struct RenderVectorTypedArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, S1, S2> {
    pub indent_str: &'a1 str,
    pub new_line: &'a2 str,
    pub processed: &'a3 mut Vec<Amf3Value>,
    pub level: i32,
    pub fixed: bool,
    pub type_name: &'a4 str,
    pub values: &'a5 [Amf3Value],
    pub add_id: &'a6 str,
    pub reference_count: &'a7 HashMap<usize, i32, S1>,
    pub object_alias: &'a8 HashMap<usize, String, S2>,
}
