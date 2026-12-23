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
pub(crate) struct RenderObjectInputs<'a, S1, S2> {
    pub indent_str: &'a str,
    pub new_line: &'a str,
    pub processed: &'a mut Vec<Amf3Value>,
    pub level: i32,
    pub object: &'a std::rc::Rc<std::cell::RefCell<ObjectType>>,
    pub add_id: &'a str,
    pub reference_count: &'a HashMap<usize, i32, S1>,
    pub object_alias: &'a HashMap<usize, String, S2>,
}

/// Arguments for [`super::render_containers::render_array`].
pub(crate) struct RenderArrayInputs<'a, S1, S2> {
    pub indent_str: &'a str,
    pub new_line: &'a str,
    pub processed: &'a mut Vec<Amf3Value>,
    pub level: i32,
    pub array: &'a std::rc::Rc<std::cell::RefCell<ArrayType>>,
    pub add_id: &'a str,
    pub reference_count: &'a HashMap<usize, i32, S1>,
    pub object_alias: &'a HashMap<usize, String, S2>,
}

/// Arguments for [`super::render_containers::render_dictionary`].
pub(crate) struct RenderDictionaryInputs<'a, S1, S2> {
    pub indent_str: &'a str,
    pub new_line: &'a str,
    pub processed: &'a mut Vec<Amf3Value>,
    pub level: i32,
    pub dictionary: &'a std::rc::Rc<std::cell::RefCell<DictionaryType>>,
    pub add_id: &'a str,
    pub reference_count: &'a HashMap<usize, i32, S1>,
    pub object_alias: &'a HashMap<usize, String, S2>,
}
