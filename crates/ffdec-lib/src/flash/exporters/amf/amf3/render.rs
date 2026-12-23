// SPDX-License-Identifier: LGPL-3.0-or-later
//! Recursive renderer of the port of
//! `com.jpexs.decompiler.flash.exporters.amf.amf3.Amf3Exporter`
//! (Java `Amf3Exporter.java:113-359`). Branch bodies and
//! recursion levels follow the Java original exactly,
//! including the serialized-object loop that iterates sealed
//! keys bounded by the serialized size
//! (`Amf3Exporter.java:190-215`).

use crate::flash::exporters::amf::amf3::render_container_inputs::RenderArrayInputs;
use crate::flash::exporters::amf::amf3::render_container_inputs::RenderDictionaryInputs;
use crate::flash::exporters::amf::amf3::render_container_inputs::RenderObjectInputs;
use crate::flash::exporters::amf::amf3::render_vector_inputs::{
    RenderVectorInputs, RenderVectorOutputs, RenderVectorTypedInputs, RenderVectorTypedOutputs,
};
use std::collections::HashMap;
use std::hash::BuildHasher;

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::types::basic_type::BasicType;

use super::amf3_exporter::{
    ecma_number_to_string, escape_action_script_string, format_date_millis, indent,
};

/// Renders one level of object (Java private
/// `amfToString(indentStr, newLine, processedObjects, level, ...)`).
pub fn render_value<S1: BuildHasher, S2: BuildHasher>(
    indent_str: &str,
    new_line: &str,
    processed: &mut Vec<Amf3Value>,
    level: i32,
    value: &Amf3Value,
    reference_count: &HashMap<usize, i32, S1>,
    object_alias: &HashMap<usize, String, S2>,
) -> String {
    let key = value.identity_key().unwrap_or(0);
    let ref_count = reference_count.get(&key).copied().unwrap_or(0);
    if let Some(ret) = render_value_early(
        new_line,
        processed,
        level,
        value,
        object_alias,
        (key, ref_count),
    ) {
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
        Amf3Value::VectorInt(vector) => render_vector(
            object_alias,
            &RenderVectorInputs {
                indent_str,
                new_line,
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
            },
            &mut RenderVectorOutputs { processed },
        ),
        Amf3Value::VectorUInt(vector) => render_vector(
            object_alias,
            &RenderVectorInputs {
                indent_str,
                new_line,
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
            },
            &mut RenderVectorOutputs { processed },
        ),
        Amf3Value::VectorDouble(vector) => render_vector(
            object_alias,
            &RenderVectorInputs {
                indent_str,
                new_line,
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
            },
            &mut RenderVectorOutputs { processed },
        ),
        _ => render_value_containers(RenderValueDispatchInputs {
            indent_str,
            new_line,
            processed,
            level,
            value,
            add_id: &add_id,
            reference_count,
            object_alias,
        }),
    }
}

/// Remaining dispatch of [`render_value`].
fn render_value_containers<S1: BuildHasher, S2: BuildHasher>(
    args: RenderValueDispatchInputs<'_, S1, S2>,
) -> String {
    let RenderValueDispatchInputs {
        indent_str,
        new_line,
        processed,
        level,
        value,
        add_id,
        reference_count,
        object_alias,
    } = args;
    match value {
        Amf3Value::VectorObject(vector) => {
            let (fixed, type_name, values) = {
                let borrowed = vector.borrow();
                (
                    borrowed.is_fixed(),
                    borrowed.get_type_name().to_string(),
                    borrowed.get_values().to_vec(),
                )
            };
            super::render_vectors::render_vector_typed(
                object_alias,
                &RenderVectorTypedInputs {
                    indent_str,
                    new_line,
                    level,
                    fixed,
                    type_name: &type_name,
                    values: &values,
                    add_id,
                    reference_count,
                },
                &mut RenderVectorTypedOutputs { processed },
            )
        }
        Amf3Value::Object(object) => super::render_containers::render_object(RenderObjectInputs {
            indent_str,
            new_line,
            processed,
            level,
            object,
            add_id,
            reference_count,
            object_alias,
        }),
        Amf3Value::Array(array) => super::render_containers::render_array(RenderArrayInputs {
            indent_str,
            new_line,
            processed,
            level,
            array,
            add_id,
            reference_count,
            object_alias,
        }),
        Amf3Value::Dictionary(dictionary) => {
            super::render_containers::render_dictionary(RenderDictionaryInputs {
                indent_str,
                new_line,
                processed,
                level,
                dictionary,
                add_id,
                reference_count,
                object_alias,
            })
        }
        _ => render_value_misc_kinds(RenderValueDispatchInputs {
            indent_str,
            new_line,
            processed,
            level,
            value,
            add_id,
            reference_count,
            object_alias,
        }),
    }
}

/// Tail dispatch of [`render_value`].
fn render_value_misc_kinds<S1: BuildHasher, S2: BuildHasher>(
    args: RenderValueDispatchInputs<'_, S1, S2>,
) -> String {
    let RenderValueDispatchInputs {
        indent_str,
        new_line,
        processed,
        level,
        value,
        add_id,
        reference_count,
        object_alias,
    } = args;
    match value {
        Amf3Value::ByteArray(byte_array) => {
            let data = byte_array.borrow().get_data().to_vec();
            super::render_vectors::render_byte_array(new_line, level, add_id, &data)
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
        _ => unreachable!("handled by earlier dispatch groups"),
    }
}

/// Arguments for [`render_value_rest`].
struct RenderValueDispatchInputs<'a, S1: BuildHasher, S2: BuildHasher> {
    indent_str: &'a str,
    new_line: &'a str,
    processed: &'a mut Vec<Amf3Value>,
    level: i32,
    value: &'a Amf3Value,
    add_id: &'a str,
    reference_count: &'a HashMap<usize, i32, S1>,
    object_alias: &'a HashMap<usize, String, S2>,
}

/// Early-return guards of [`render_value`]: scalar,
/// undefined, basic, and already-referenced values.
fn render_value_early<S2: BuildHasher>(
    new_line: &str,
    processed: &[Amf3Value],
    level: i32,
    value: &Amf3Value,
    object_alias: &HashMap<usize, String, S2>,
    key_ref_count: (usize, i32),
) -> Option<String> {
    let (key, ref_count) = key_ref_count;
    if let Amf3Value::Str(text) = value {
        let mut ret = String::from("\"");
        ret.push_str(&escape_action_script_string(text));
        ret.push('"');
        return Some(ret);
    }
    if matches!(
        value,
        Amf3Value::Int(_) | Amf3Value::Double(_) | Amf3Value::Bool(_)
    ) {
        return Some(ecma_number_to_string(value));
    }
    if value.is_basic(BasicType::Undefined) {
        let mut ret = String::from("{");
        ret.push_str(new_line);
        ret.push_str(&indent(level + 1));
        ret.push_str("\"type\": \"Undefined\"");
        ret.push_str(new_line);
        ret.push_str(&indent(level));
        ret.push('}');
        return Some(ret);
    }
    if let Amf3Value::Basic(basic) = value {
        return Some(basic.to_string());
    }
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
        return Some(ret);
    }
    None
}

fn render_vector<S1: BuildHasher, S2: BuildHasher>(
    object_alias: &HashMap<usize, String, S2>,
    inputs: &RenderVectorInputs<'_, S1>,
    outputs: &mut RenderVectorOutputs<'_>,
) -> String {
    let indent_str = inputs.indent_str;
    let new_line = inputs.new_line;
    let level = inputs.level;
    let fixed = inputs.fixed;
    let type_name = inputs.type_name;
    let values = inputs.values;
    let add_id = inputs.add_id;
    let reference_count = inputs.reference_count;
    let processed = &mut *outputs.processed;

    super::render_vectors::render_vector_typed(
        object_alias,
        &RenderVectorTypedInputs {
            indent_str,
            new_line,
            level,
            fixed,
            type_name,
            values,
            add_id,
            reference_count,
        },
        &mut RenderVectorTypedOutputs { processed },
    )
}
