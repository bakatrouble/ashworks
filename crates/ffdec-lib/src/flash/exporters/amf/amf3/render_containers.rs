// SPDX-License-Identifier: LGPL-3.0-or-later
//! Container branches (object/array/dictionary) of the port
//! of `com.jpexs.decompiler.flash.exporters.amf.amf3.Amf3Exporter`;
//! split from `render` for the 400-line layout limit.

use std::hash::BuildHasher;

use crate::flash::amf::amf3::Amf3Value;

use super::amf3_exporter::{byte_array_to_hex, indent};
use super::render::render_value;

use super::render_containers_args::{RenderArrayArgs, RenderDictionaryArgs, RenderObjectArgs};

#[expect(
    clippy::too_many_lines,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub(crate) fn render_object<S1: BuildHasher, S2: BuildHasher>(
    args: RenderObjectArgs<'_, '_, '_, '_, '_, '_, '_, S1, S2>,
) -> String {
    let RenderObjectArgs {
        indent_str,
        new_line,
        processed,
        level,
        object,
        add_id,
        reference_count,
        object_alias,
    } = args;
    let (
        is_serialized,
        dynamic,
        class_name,
        serialized_data,
        serialized_size,
        sealed_keys,
        sealed_values,
        dynamic_keys,
        dynamic_values,
    ) = {
        let borrowed = object.borrow();
        let sealed_keys = borrowed.sealed_members_key_set();
        let sealed_values: Vec<Amf3Value> = sealed_keys
            .iter()
            .map(|key| {
                borrowed
                    .get_sealed_member(key)
                    .cloned()
                    .unwrap_or_else(Amf3Value::unknown)
            })
            .collect();
        let dynamic_keys = borrowed.dynamic_members_key_set();
        let dynamic_values: Vec<Amf3Value> = dynamic_keys
            .iter()
            .map(|key| {
                borrowed
                    .get_dynamic_member(key)
                    .cloned()
                    .unwrap_or_else(Amf3Value::unknown)
            })
            .collect();
        (
            borrowed.is_serialized(),
            borrowed.is_dynamic(),
            borrowed.get_class_name().to_string(),
            borrowed.get_serialized_data().map(<[u8]>::to_vec),
            borrowed.serialized_members_size(),
            sealed_keys,
            sealed_values,
            dynamic_keys,
            dynamic_values,
        )
    };
    let mut ret = String::from("{");
    ret.push_str(new_line);
    ret.push_str(&indent(level + 1));
    ret.push_str("\"type\": \"Object\",");
    ret.push_str(new_line);
    ret.push_str(add_id);
    ret.push_str(&indent(level + 1));
    ret.push_str("\"className\": ");
    ret.push_str(&render_value(
        indent_str,
        new_line,
        processed,
        level,
        &Amf3Value::Str(class_name),
        reference_count,
        object_alias,
    ));
    ret.push(',');
    ret.push_str(new_line);
    if is_serialized {
        match serialized_data {
            None => {
                ret.push_str(&indent(level + 1));
                ret.push_str("\"serialized\": unknown");
                ret.push_str(new_line);
            }
            Some(data) => {
                ret.push_str(&indent(level + 1));
                {
                    use std::fmt::Write as _;
                    let _ = write!(ret, "\"serialized\": \"{}\",", byte_array_to_hex(&data));
                }
                ret.push_str(new_line);
                if serialized_size > 0 {
                    ret.push_str(&indent(level + 1));
                    ret.push_str("\"unserializedMembers\": {");
                    ret.push_str(new_line);
                    // Java iterates sealed keys here, bounded by
                    // the serialized size (Amf3Exporter.java:196-208).
                    for (index, (key, member)) in sealed_keys.iter().zip(&sealed_values).enumerate()
                    {
                        ret.push_str(&indent(level + 2));
                        ret.push_str(&render_value(
                            indent_str,
                            new_line,
                            processed,
                            level + 2,
                            &Amf3Value::Str(key.clone()),
                            reference_count,
                            object_alias,
                        ));
                        ret.push(':');
                        ret.push_str(&render_value(
                            indent_str,
                            new_line,
                            processed,
                            level + 1,
                            member,
                            reference_count,
                            object_alias,
                        ));
                        if index + 1 < serialized_size {
                            ret.push(',');
                            ret.push_str(new_line);
                        } else {
                            ret.push_str(new_line);
                        }
                    }
                    ret.push_str(&indent(level + 1));
                    ret.push('}');
                    ret.push_str(new_line);
                }
            }
        }
    } else {
        ret.push_str(&indent(level + 1));
        {
            use std::fmt::Write as _;
            let _ = write!(ret, "\"dynamic\": {dynamic},");
        }
        ret.push_str(new_line);
        ret.push_str(&indent(level + 1));
        ret.push_str("\"sealedMembers\": {");
        ret.push_str(new_line);
        for (index, (key, member)) in sealed_keys.iter().zip(&sealed_values).enumerate() {
            ret.push_str(&indent(level + 2));
            ret.push_str(&render_value(
                indent_str,
                new_line,
                processed,
                level + 2,
                &Amf3Value::Str(key.clone()),
                reference_count,
                object_alias,
            ));
            ret.push(':');
            ret.push_str(&render_value(
                indent_str,
                new_line,
                processed,
                level + 1,
                member,
                reference_count,
                object_alias,
            ));
            if index + 1 < sealed_values.len() {
                ret.push(',');
                ret.push_str(new_line);
            } else {
                ret.push_str(new_line);
            }
        }
        ret.push_str(&indent(level + 1));
        ret.push('}');
        ret.push(',');
        ret.push_str(new_line);
        ret.push_str(&indent(level + 1));
        ret.push_str("\"dynamicMembers\": {");
        ret.push_str(new_line);
        for (index, (key, member)) in dynamic_keys.iter().zip(&dynamic_values).enumerate() {
            ret.push_str(&indent(level + 2));
            ret.push_str(&render_value(
                indent_str,
                new_line,
                processed,
                level + 2,
                &Amf3Value::Str(key.clone()),
                reference_count,
                object_alias,
            ));
            ret.push_str(": ");
            ret.push_str(&render_value(
                indent_str,
                new_line,
                processed,
                level + 2,
                member,
                reference_count,
                object_alias,
            ));
            if index + 1 < dynamic_values.len() {
                ret.push(',');
            }
            ret.push_str(new_line);
        }
        ret.push_str(&indent(level + 1));
        ret.push('}');
        ret.push_str(new_line);
    }
    ret.push_str(&indent(level));
    ret.push('}');
    ret
}

pub(crate) fn render_array<S1: BuildHasher, S2: BuildHasher>(
    args: RenderArrayArgs<'_, '_, '_, '_, '_, '_, '_, S1, S2>,
) -> String {
    let RenderArrayArgs {
        indent_str,
        new_line,
        processed,
        level,
        array,
        add_id,
        reference_count,
        object_alias,
    } = args;
    let (dense_values, assoc_entries) = {
        let borrowed = array.borrow();
        let assoc = borrowed.get_associative_values();
        let owned: Vec<(String, Amf3Value)> = assoc
            .entry_set()
            .into_iter()
            .map(|(key, value)| (key, value.clone()))
            .collect();
        (borrowed.get_dense_values(), owned)
    };
    let assoc_count = assoc_entries.len();
    let mut ret = String::from("{");
    ret.push_str(new_line);
    ret.push_str(&indent(level + 1));
    ret.push_str("\"type\": \"Array\",");
    ret.push_str(new_line);
    ret.push_str(add_id);
    ret.push_str(&indent(level + 1));
    ret.push_str("\"denseValues\": [");
    for (index, item) in dense_values.iter().enumerate() {
        if index > 0 {
            ret.push_str(", ");
        }
        ret.push_str(&render_value(
            indent_str,
            new_line,
            processed,
            level + 2,
            item,
            reference_count,
            object_alias,
        ));
    }
    ret.push_str("],");
    ret.push_str(new_line);
    ret.push_str(&indent(level + 1));
    ret.push_str("\"associativeValues\": {");
    if assoc_count > 0 {
        ret.push_str(new_line);
    }
    for (index, (key, member)) in assoc_entries.iter().enumerate() {
        ret.push_str(&indent(level + 2));
        ret.push_str(&render_value(
            indent_str,
            new_line,
            processed,
            level + 1,
            &Amf3Value::Str(key.clone()),
            reference_count,
            object_alias,
        ));
        ret.push_str(" : ");
        ret.push_str(&render_value(
            indent_str,
            new_line,
            processed,
            level + 1,
            member,
            reference_count,
            object_alias,
        ));
        if index + 1 < assoc_count {
            ret.push(',');
        }
        ret.push_str(new_line);
    }
    if assoc_count > 0 {
        ret.push_str(&indent(level + 1));
    }
    ret.push('}');
    ret.push_str(new_line);
    ret.push_str(&indent(level));
    ret.push('}');
    ret
}

pub(crate) fn render_dictionary<S1: BuildHasher, S2: BuildHasher>(
    args: RenderDictionaryArgs<'_, '_, '_, '_, '_, '_, '_, S1, S2>,
) -> String {
    let RenderDictionaryArgs {
        indent_str,
        new_line,
        processed,
        level,
        dictionary,
        add_id,
        reference_count,
        object_alias,
    } = args;
    let (weak_keys, entries) = {
        let borrowed = dictionary.borrow();
        (borrowed.has_weak_keys(), borrowed.entries().to_vec())
    };
    let count = entries.len();
    let mut ret = String::from("{");
    ret.push_str(new_line);
    ret.push_str(&indent(level + 1));
    ret.push_str("\"type\": \"Dictionary\",");
    ret.push_str(new_line);
    ret.push_str(add_id);
    ret.push_str(&indent(level + 1));
    {
        use std::fmt::Write as _;
        let _ = write!(ret, "\"weakKeys\": {weak_keys},");
    }
    ret.push_str(new_line);
    ret.push_str(&indent(level + 1));
    ret.push_str("\"entries\": [");
    ret.push_str(new_line);
    for (index, (key, member)) in entries.iter().enumerate() {
        ret.push_str(&indent(level + 2));
        ret.push('{');
        ret.push_str(new_line);
        ret.push_str(&indent(level + 3));
        ret.push_str("\"key\": ");
        ret.push_str(&render_value(
            indent_str,
            new_line,
            processed,
            level + 3,
            key,
            reference_count,
            object_alias,
        ));
        ret.push(',');
        ret.push_str(new_line);
        ret.push_str(&indent(level + 3));
        ret.push_str("\"value\": ");
        ret.push_str(&render_value(
            indent_str,
            new_line,
            processed,
            level + 3,
            member,
            reference_count,
            object_alias,
        ));
        ret.push_str(new_line);
        ret.push_str(&indent(level + 2));
        ret.push('}');
        if index + 1 < count {
            ret.push(',');
        }
        ret.push_str(new_line);
    }
    ret.push_str(&indent(level + 1));
    ret.push(']');
    ret.push_str(new_line);
    ret.push_str(&indent(level));
    ret.push('}');
    ret
}
