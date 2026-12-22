// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundles for the container renderers in
//! `render_containers` (split out for the 400-line
//! layout limit).

use std::collections::HashMap;

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::types::array_type::ArrayType;
use crate::flash::amf::amf3::types::dictionary_type::DictionaryType;
use crate::flash::amf::amf3::types::object_type::ObjectType;

/// Arguments for [`super::render_containers::render_object`].
pub(crate) struct RenderObjectArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, S1, S2> {
    pub indent_str: &'a1 str,
    pub new_line: &'a2 str,
    pub processed: &'a3 mut Vec<Amf3Value>,
    pub level: i32,
    pub object: &'a4 std::rc::Rc<std::cell::RefCell<ObjectType>>,
    pub add_id: &'a5 str,
    pub reference_count: &'a6 HashMap<usize, i32, S1>,
    pub object_alias: &'a7 HashMap<usize, String, S2>,
}

/// Arguments for [`super::render_containers::render_array`].
pub(crate) struct RenderArrayArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, S1, S2> {
    pub indent_str: &'a1 str,
    pub new_line: &'a2 str,
    pub processed: &'a3 mut Vec<Amf3Value>,
    pub level: i32,
    pub array: &'a4 std::rc::Rc<std::cell::RefCell<ArrayType>>,
    pub add_id: &'a5 str,
    pub reference_count: &'a6 HashMap<usize, i32, S1>,
    pub object_alias: &'a7 HashMap<usize, String, S2>,
}

/// Arguments for [`super::render_containers::render_dictionary`].
pub(crate) struct RenderDictionaryArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, S1, S2> {
    pub indent_str: &'a1 str,
    pub new_line: &'a2 str,
    pub processed: &'a3 mut Vec<Amf3Value>,
    pub level: i32,
    pub dictionary: &'a4 std::rc::Rc<std::cell::RefCell<DictionaryType>>,
    pub add_id: &'a5 str,
    pub reference_count: &'a6 HashMap<usize, i32, S1>,
    pub object_alias: &'a7 HashMap<usize, String, S2>,
}
