// SPDX-License-Identifier: LGPL-3.0-or-later
//! `simplifySomething` core (split from
//! `helpers` for the layout gate; FLEX-265):
//! Java `GraphTargetItem.simplifySomething`
//! plus the owned-box core (`simplify_owned`).

use crate::graph::graph_target_item::GraphTargetItem;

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
    // FLEX-265: delegate to the owned core (one
    // clone total instead of trait-default clone +
    // keep-path clone).
    simplify_owned(item.clone_box(), implicit_coerce)
}

/// Owned core of `simplify_something`: keep-item
/// paths return the box unchanged (no clone).
#[allow(
    clippy::nonminimal_bool,
    reason = "Java condition ported as written (simplifySomething)"
)]
#[must_use]
pub fn simplify_owned(
    item: Box<dyn GraphTargetItem>,
    implicit_coerce: &str,
) -> Box<dyn GraphTargetItem> {
    use crate::flash::EcmaValue;
    if item.is_simple_value() && implicit_coerce.is_empty() {
        return item;
    }
    if !item.is_compile_time() && !(!implicit_coerce.is_empty() && item.is_converted_compile_time())
    {
        return item;
    }
    let Some(result) = item.get_result() else {
        return item;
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
            dialect.copy_coerce(&*item, converted_item)
        }
        None => item,
    }
}
