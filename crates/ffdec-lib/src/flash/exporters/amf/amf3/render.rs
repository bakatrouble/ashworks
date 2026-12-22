// SPDX-License-Identifier: LGPL-3.0-or-later
//! Recursive renderer of the port of
//! `com.jpexs.decompiler.flash.exporters.amf.amf3.Amf3Exporter`
//! (Java `Amf3Exporter.java:113-359`). Branch bodies and
//! recursion levels follow the Java original exactly,
//! including the serialized-object loop that iterates sealed
//! keys bounded by the serialized size
//! (`Amf3Exporter.java:190-215`).

use crate::flash::exporters::amf::amf3::render_args::{RenderVectorArgs, RenderVectorTypedArgs};
use crate::flash::exporters::amf::amf3::render_containers_args::RenderArrayArgs;
use crate::flash::exporters::amf::amf3::render_containers_args::RenderDictionaryArgs;
use crate::flash::exporters::amf::amf3::render_containers_args::RenderObjectArgs;
use std::collections::HashMap;
use std::hash::BuildHasher;

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::types::basic_type::BasicType;

use super::amf3_exporter::{
    byte_array_to_hex, ecma_number_to_string, escape_action_script_string, format_date_millis,
    indent,
};

/// Renders one level of object (Java private
/// `amfToString(indentStr, newLine, processedObjects, level, ...)`).
#[expect(
    clippy::too_many_lines,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub fn render_value<S1: BuildHasher, S2: BuildHasher>(
    indent_str: &str,
    new_line: &str,
    processed: &mut Vec<Amf3Value>,
    level: i32,
    value: &Amf3Value,
    reference_count: &HashMap<usize, i32, S1>,
    object_alias: &HashMap<usize, String, S2>,
) -> String {
    if let Amf3Value::Str(text) = value {
        let mut ret = String::from("\"");
        ret.push_str(&escape_action_script_string(text));
        ret.push('"');
        return ret;
    }
    if matches!(
        value,
        Amf3Value::Int(_) | Amf3Value::Double(_) | Amf3Value::Bool(_)
    ) {
        return ecma_number_to_string(value);
    }
    if value.is_basic(BasicType::Undefined) {
        let mut ret = String::from("{");
        ret.push_str(new_line);
        ret.push_str(&indent(level + 1));
        ret.push_str("\"type\": \"Undefined\"");
        ret.push_str(new_line);
        ret.push_str(&indent(level));
        ret.push('}');
        return ret;
    }
    if let Amf3Value::Basic(basic) = value {
        return basic.to_string();
    }

    let key = value.identity_key().unwrap_or(0);
    let ref_count = reference_count.get(&key).copied().unwrap_or(0);
    if ref_count > 1 && processed.iter().any(|seen| seen.same_instance(value)) {
        let mut ret = String::from("{");
        ret.push_str(new_line);
        ret.push_str(&indent(level + 1));
        ret.push_str("\"type\": \"Reference\",");
        ret.push_str(new_line);
        ret.push_str(&indent(level + 1));
        ret.push_str("\"referencedId\": \"");
        ret.push_str(object_alias.get(&key).map_or("", String::as_str));
        ret.push('"');
        ret.push_str(new_line);
        ret.push_str(&indent(level));
        ret.push('}');
        return ret;
    }
    processed.push(value.clone());

    let add_id = if ref_count > 1 {
        format!(
            "{}\"id\": \"{}\",{}",
            indent(level + 1),
            object_alias.get(&key).map_or("", String::as_str),
            new_line
        )
    } else {
        String::new()
    };

    match value {
        Amf3Value::VectorInt(vector) => render_vector(RenderVectorArgs {
            indent_str,
            new_line,
            processed,
            level,
            fixed: vector.borrow().is_fixed(),
            type_name: "int",
            values: &vector
                .borrow()
                .get_values()
                .iter()
                .map(|item| Amf3Value::Int(*item))
                .collect::<Vec<_>>(),
            add_id: &add_id,
            reference_count,
            object_alias,
        }),
        Amf3Value::VectorUInt(vector) => render_vector(RenderVectorArgs {
            indent_str,
            new_line,
            processed,
            level,
            fixed: vector.borrow().is_fixed(),
            type_name: "uint",
            values: &vector
                .borrow()
                .get_values()
                .iter()
                .map(|item| Amf3Value::Int(*item))
                .collect::<Vec<_>>(),
            add_id: &add_id,
            reference_count,
            object_alias,
        }),
        Amf3Value::VectorDouble(vector) => render_vector(RenderVectorArgs {
            indent_str,
            new_line,
            processed,
            level,
            fixed: vector.borrow().is_fixed(),
            type_name: "Number",
            values: &vector
                .borrow()
                .get_values()
                .iter()
                .map(|item| Amf3Value::Double(*item))
                .collect::<Vec<_>>(),
            add_id: &add_id,
            reference_count,
            object_alias,
        }),
        Amf3Value::VectorObject(vector) => {
            let (fixed, type_name, values) = {
                let borrowed = vector.borrow();
                (
                    borrowed.is_fixed(),
                    borrowed.get_type_name().to_string(),
                    borrowed.get_values().to_vec(),
                )
            };
            render_vector_typed(RenderVectorTypedArgs {
                indent_str,
                new_line,
                processed,
                level,
                fixed,
                type_name: &type_name,
                values: &values,
                add_id: &add_id,
                reference_count,
                object_alias,
            })
        }
        Amf3Value::Object(object) => super::render_containers::render_object(RenderObjectArgs {
            indent_str,
            new_line,
            processed,
            level,
            object,
            add_id: &add_id,
            reference_count,
            object_alias,
        }),
        Amf3Value::Array(array) => super::render_containers::render_array(RenderArrayArgs {
            indent_str,
            new_line,
            processed,
            level,
            array,
            add_id: &add_id,
            reference_count,
            object_alias,
        }),
        Amf3Value::Dictionary(dictionary) => {
            super::render_containers::render_dictionary(RenderDictionaryArgs {
                indent_str,
                new_line,
                processed,
                level,
                dictionary,
                add_id: &add_id,
                reference_count,
                object_alias,
            })
        }
        Amf3Value::ByteArray(byte_array) => {
            let data = byte_array.borrow().get_data().to_vec();
            render_byte_array(new_line, level, &add_id, &data)
        }
        Amf3Value::Date(date) => {
            let millis = date.borrow().get_val();
            let formatted = format_date_millis(millis);
            format!(
                "{{{new_line}{}\"type\": \"Date\",{new_line}{add_id}{}\"value\": {}{new_line}{}}}",
                indent(level + 1),
                indent(level + 1),
                render_value(
                    indent_str,
                    new_line,
                    processed,
                    level,
                    &Amf3Value::Str(formatted),
                    reference_count,
                    object_alias,
                ),
                indent(level),
            )
        }
        Amf3Value::XmlDoc(xml_doc) => {
            let data = xml_doc.borrow().get_data().to_string();
            format!(
                "{{{new_line}{}\"type\": \"XMLDocument\",{new_line}{add_id}{}\"value\": {}{new_line}{}}}",
                indent(level + 1),
                indent(level + 1),
                render_value(
                    indent_str,
                    new_line,
                    processed,
                    level,
                    &Amf3Value::Str(data),
                    reference_count,
                    object_alias,
                ),
                indent(level),
            )
        }
        Amf3Value::Xml(xml) => {
            let data = xml.borrow().get_data().to_string();
            format!(
                "{{{new_line}{}\"type\": \"XML\",{new_line}{add_id}{}\"value\": {}{new_line}{}}}",
                indent(level + 1),
                indent(level + 1),
                render_value(
                    indent_str,
                    new_line,
                    processed,
                    level,
                    &Amf3Value::Str(data),
                    reference_count,
                    object_alias,
                ),
                indent(level),
            )
        }
        Amf3Value::Basic(_)
        | Amf3Value::Bool(_)
        | Amf3Value::Int(_)
        | Amf3Value::Double(_)
        | Amf3Value::Str(_) => unreachable!("handled above"),
    }
}

fn render_byte_array(new_line: &str, level: i32, add_id: &str, data: &[u8]) -> String {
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

fn render_vector<S1: BuildHasher, S2: BuildHasher>(
    args: RenderVectorArgs<'_, '_, '_, '_, '_, '_, '_, '_, S1, S2>,
) -> String {
    let RenderVectorArgs {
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
    render_vector_typed(RenderVectorTypedArgs {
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
    })
}

fn render_vector_typed<S1: BuildHasher, S2: BuildHasher>(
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
