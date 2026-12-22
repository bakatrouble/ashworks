// SPDX-License-Identifier: LGPL-3.0-or-later
//! Serialized/dynamic branches of
//! `render_containers::render_object` (split for the
//! layout limit).

use std::collections::HashMap;
use std::hash::BuildHasher;

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::types::object_type::ObjectType;

use super::amf3_exporter::{byte_array_to_hex, indent};
use super::render::render_value;

/// Shared render context of the `render_object`
/// branches.
pub(super) struct RenderObjectCtx<'a, S1: BuildHasher, S2: BuildHasher> {
    pub(super) indent_str: &'a str,
    pub(super) new_line: &'a str,
    pub(super) processed: &'a mut Vec<Amf3Value>,
    pub(super) level: i32,
    pub(super) reference_count: &'a HashMap<usize, i32, S1>,
    pub(super) object_alias: &'a HashMap<usize, String, S2>,
}

/// Serialized branch of `render_object`.
pub(super) fn render_serialized_members<S1: BuildHasher, S2: BuildHasher>(
    ret: &mut String,
    ctx: &mut RenderObjectCtx<'_, S1, S2>,
    serialized_data: Option<&[u8]>,
    serialized_size: usize,
    sealed_keys: &[String],
    sealed_values: &[Amf3Value],
) {
    let level = ctx.level;
    match serialized_data {
        None => {
            ret.push_str(&indent(level + 1));
            ret.push_str("\"serialized\": unknown");
            ret.push_str(ctx.new_line);
        }
        Some(data) => {
            ret.push_str(&indent(level + 1));
            {
                use std::fmt::Write as _;
                let _ = write!(ret, "\"serialized\": \"{}\",", byte_array_to_hex(data));
            }
            ret.push_str(ctx.new_line);
            if serialized_size > 0 {
                ret.push_str(&indent(level + 1));
                ret.push_str("\"unserializedMembers\": {");
                ret.push_str(ctx.new_line);
                // Java iterates sealed keys here, bounded by
                // the serialized size (Amf3Exporter.java:196-208).
                for (index, (key, member)) in sealed_keys.iter().zip(sealed_values).enumerate() {
                    ret.push_str(&indent(level + 2));
                    ret.push_str(&render_value(
                        ctx.indent_str,
                        ctx.new_line,
                        ctx.processed,
                        level + 2,
                        &Amf3Value::Str(key.clone()),
                        ctx.reference_count,
                        ctx.object_alias,
                    ));
                    ret.push(':');
                    ret.push_str(&render_value(
                        ctx.indent_str,
                        ctx.new_line,
                        ctx.processed,
                        level + 1,
                        member,
                        ctx.reference_count,
                        ctx.object_alias,
                    ));
                    if index + 1 < serialized_size {
                        ret.push(',');
                        ret.push_str(ctx.new_line);
                    } else {
                        ret.push_str(ctx.new_line);
                    }
                }
                ret.push_str(&indent(level + 1));
                ret.push('}');
                ret.push_str(ctx.new_line);
            }
        }
    }
}

/// Dynamic branch of `render_object`.
pub(super) fn render_dynamic_members<S1: BuildHasher, S2: BuildHasher>(
    ret: &mut String,
    ctx: &mut RenderObjectCtx<'_, S1, S2>,
    dynamic: bool,
    sealed_keys: &[String],
    sealed_values: &[Amf3Value],
    dynamic_keys: &[String],
    dynamic_values: &[Amf3Value],
) {
    let level = ctx.level;
    ret.push_str(&indent(level + 1));
    {
        use std::fmt::Write as _;
        let _ = write!(ret, "\"dynamic\": {dynamic},");
    }
    ret.push_str(ctx.new_line);
    ret.push_str(&indent(level + 1));
    ret.push_str("\"sealedMembers\": {");
    ret.push_str(ctx.new_line);
    for (index, (key, member)) in sealed_keys.iter().zip(sealed_values).enumerate() {
        ret.push_str(&indent(level + 2));
        ret.push_str(&render_value(
            ctx.indent_str,
            ctx.new_line,
            ctx.processed,
            level + 2,
            &Amf3Value::Str(key.clone()),
            ctx.reference_count,
            ctx.object_alias,
        ));
        ret.push(':');
        ret.push_str(&render_value(
            ctx.indent_str,
            ctx.new_line,
            ctx.processed,
            level + 1,
            member,
            ctx.reference_count,
            ctx.object_alias,
        ));
        if index + 1 < sealed_values.len() {
            ret.push(',');
            ret.push_str(ctx.new_line);
        } else {
            ret.push_str(ctx.new_line);
        }
    }
    ret.push_str(&indent(level + 1));
    ret.push('}');
    ret.push(',');
    ret.push_str(ctx.new_line);
    ret.push_str(&indent(level + 1));
    ret.push_str("\"dynamicMembers\": {");
    ret.push_str(ctx.new_line);
    for (index, (key, member)) in dynamic_keys.iter().zip(dynamic_values).enumerate() {
        ret.push_str(&indent(level + 2));
        ret.push_str(&render_value(
            ctx.indent_str,
            ctx.new_line,
            ctx.processed,
            level + 2,
            &Amf3Value::Str(key.clone()),
            ctx.reference_count,
            ctx.object_alias,
        ));
        ret.push_str(": ");
        ret.push_str(&render_value(
            ctx.indent_str,
            ctx.new_line,
            ctx.processed,
            level + 2,
            member,
            ctx.reference_count,
            ctx.object_alias,
        ));
        if index + 1 < dynamic_values.len() {
            ret.push(',');
        }
        ret.push_str(ctx.new_line);
    }
    ret.push_str(&indent(level + 1));
    ret.push('}');
    ret.push_str(ctx.new_line);
}

/// Extracted parts of `render_object`:
/// (is_serialized, dynamic, class_name,
/// serialized_data, serialized_size, sealed_keys,
/// sealed_values, dynamic_keys, dynamic_values).
pub(super) type ObjectRenderParts = (
    bool,
    bool,
    String,
    Option<Vec<u8>>,
    usize,
    Vec<String>,
    Vec<Amf3Value>,
    Vec<String>,
    Vec<Amf3Value>,
);

/// Extracted object parts of `render_object`.
pub(super) fn object_render_parts(
    object: &std::rc::Rc<std::cell::RefCell<ObjectType>>,
) -> ObjectRenderParts {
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
}
