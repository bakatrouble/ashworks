// SPDX-License-Identifier: LGPL-3.0-or-later
//! Helper functions of `GraphTargetItem` (split of
//! `GraphTargetItem.java` at the free-function seam):
//! `simplifySomething`, `objectsValueEquals`, `appendCommands` /
//! `appendBlock`, `toStringSemicoloned`.

use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalData;

/// Java `GraphTargetItem.objectsValueEquals` for two items
/// (null handling at call sites via `Option`).
pub fn objects_value_equals(a: &dyn GraphTargetItem, b: &dyn GraphTargetItem) -> bool {
    a.value_equals(b)
}

/// Java `GraphTargetItem.simplifySomething`: simplifies a
/// compile-time item to its dialect's literal item under the
/// implicit coerce. Null dialect or null result keeps the item
/// (Java `valToItem(null)` outcomes are dialect-specific and land
/// with the dialect impls).
#[allow(
    clippy::nonminimal_bool,
    reason = "Java condition ported as written (simplifySomething)"
)]
pub fn simplify_something(
    item: &dyn GraphTargetItem,
    implicit_coerce: &str,
) -> Box<dyn GraphTargetItem> {
    use crate::flash::EcmaValue;
    if item.is_simple_value() && implicit_coerce.is_empty() {
        return item.clone_box();
    }
    if !item.is_compile_time() && !(!implicit_coerce.is_empty() && item.is_converted_compile_time())
    {
        return item.clone_box();
    }
    let Some(result) = item.get_result() else {
        return item.clone_box();
    };
    let converted = match implicit_coerce {
        "String" => EcmaValue::Str(result.to_string_value()),
        "Number" => EcmaValue::Number(result.to_number()),
        "int" => EcmaValue::Number(f64::from(result.to_int32())),
        "Boolean" => EcmaValue::Bool(result.to_boolean()),
        _ => result,
    };
    match &item.base().dialect {
        Some(dialect) => {
            let converted_item = dialect.val_to_item(&converted);
            dialect.copy_coerce(item, converted_item)
        }
        None => item.clone_box(),
    }
}

/// Java `GraphTargetItem.toStringSemicoloned` core: `appendTry`
/// plus `;` when needed (offset/highlight bracketing deferred
/// with the highlighted-writer slice).
pub fn to_string_semicoloned(
    item: &dyn GraphTargetItem,
    writer: &mut GraphTextWriter,
    local_data: &LocalData,
) {
    item.append_try(writer, local_data);
    if item.needs_semicolon() {
        writer.append(";");
    }
}

/// Java `GraphTargetItem.appendCommands` (line-info placement is
/// disabled in Java — `useLineInfo = false` — ported as written).
#[allow(
    clippy::nonminimal_bool,
    reason = "Java condition ported as written (appendCommands, useLineInfo=false)"
)]
pub fn append_commands(
    prev_line_item: Option<&dyn GraphTargetItem>,
    writer: &mut GraphTextWriter,
    local_data: &LocalData,
    commands: &[Box<dyn GraphTargetItem>],
    as_block: bool,
) {
    let use_line_info = false;
    let mut prev_line = prev_line_item.map_or(0, GraphTargetItem::get_line);
    if as_block {
        writer.start_block();
    }
    let mut first = true;
    let mut prev_comment = String::new();
    for ti in commands {
        if !ti.is_empty() {
            let ti_line = ti.get_line();
            if !first
                && (!use_line_info
                    || ti_line < 1
                    || prev_line < 1
                    || (prev_line >= 1 && prev_line != ti_line))
            {
                if !prev_comment.is_empty() {
                    writer.append(" //");
                    writer.append(&prev_comment);
                }
                writer.new_line();
            } else if !prev_comment.is_empty() {
                let comment = format!(" /*{prev_comment} */ ");
                writer.append(&comment);
            }
            prev_line = ti_line;
            first = false;
            to_string_semicoloned(ti.as_ref(), writer, local_data);
            prev_comment.clone_from(&ti.base().comment);
        }
    }
    if !prev_comment.is_empty() {
        writer.append(" //");
        writer.append(&prev_comment);
    }
    if as_block {
        if !first {
            writer.new_line();
        }
        writer.end_block();
    }
}

/// Java `GraphTargetItem.appendBlock`.
pub fn append_block(
    prev_line_item: Option<&dyn GraphTargetItem>,
    writer: &mut GraphTextWriter,
    local_data: &LocalData,
    commands: &[Box<dyn GraphTargetItem>],
) {
    append_commands(prev_line_item, writer, local_data, commands, true);
}
