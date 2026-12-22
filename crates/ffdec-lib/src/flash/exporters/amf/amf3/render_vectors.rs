// SPDX-License-Identifier: LGPL-3.0-or-later
//! Byte-array and typed-vector rendering (split of
//! `render.rs` for the layout limit).

use std::hash::BuildHasher;

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::exporters::amf::amf3::render_args::RenderVectorTypedArgs;

use super::amf3_exporter::{byte_array_to_hex, indent};
use super::render::render_value;

pub(super) fn render_byte_array(new_line: &str, level: i32, add_id: &str, data: &[u8]) -> String {
    let mut ret = String::from("{");
    ret.push_str(new_line);
    ret.push_str(&indent(level + 1));
    ret.push_str("\"type\": \"ByteArray\",");
    ret.push_str(new_line);
    ret.push_str(add_id);
    ret.push_str(&indent(level + 1));
    ret.push_str("\"value\": \"");
    ret.push_str(&byte_array_to_hex(data));
    ret.push('"');
    ret.push_str(new_line);
    ret.push_str(&indent(level));
    ret.push('}');
    ret
}

pub(super) fn render_vector_typed<S1: BuildHasher, S2: BuildHasher>(
    args: RenderVectorTypedArgs<'_, '_, '_, '_, '_, '_, '_, '_, S1, S2>,
) -> String {
    let RenderVectorTypedArgs {
        indent_str,
        new_line,
        processed,
        level,
        fixed,
        type_name,
        values,
        add_id,
        reference_count,
        object_alias,
    } = args;
    let mut ret = String::from("{");
    ret.push_str(new_line);
    ret.push_str(&indent(level + 1));
    ret.push_str("\"type\": \"Vector\",");
    ret.push_str(new_line);
    ret.push_str(add_id);
    ret.push_str(&indent(level + 1));
    {
        use std::fmt::Write as _;
        let _ = write!(ret, "\"fixed\": {fixed},");
    }
    ret.push_str(new_line);
    ret.push_str(&indent(level + 1));
    ret.push_str("\"subtype\": ");
    ret.push_str(&render_value(
        indent_str,
        new_line,
        processed,
        level,
        &Amf3Value::Str(type_name.to_string()),
        reference_count,
        object_alias,
    ));
    ret.push(',');
    ret.push_str(new_line);
    ret.push_str(&indent(level + 1));
    ret.push_str("\"values\": [");
    for (index, item) in values.iter().enumerate() {
        if index > 0 {
            ret.push_str(", ");
        }
        ret.push_str(&render_value(
            indent_str,
            new_line,
            processed,
            level + 1,
            item,
            reference_count,
            object_alias,
        ));
    }
    ret.push(']');
    ret.push_str(new_line);
    ret.push_str(&indent(level));
    ret.push('}');
    ret
}
