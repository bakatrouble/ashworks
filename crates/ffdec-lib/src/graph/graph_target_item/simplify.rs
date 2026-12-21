// SPDX-License-Identifier: LGPL-3.0-or-later
//! `simplifySomething` core (split from
//! `helpers` for the layout limit;):
//! Java `GraphTargetItem.simplifySomething`
//! over the arena item.

/// Java `GraphTargetItem.simplifySomething`: simplifies a
/// compile-time item to its dialect's literal item under the
/// implicit coerce. Null dialect or null result keeps the item
/// (Java `valToItem(null)` outcomes are dialect-specific and land
/// with the dialect impls).
#[expect(
    clippy::nonminimal_bool,
    reason = "Java condition ported as written (simplifySomething)"
)]
#[must_use]
pub fn simplify_something(
    item: crate::graph::item_arena::ItemId,
    implicit_coerce: &str,
) -> crate::graph::item_arena::ItemId {
    use crate::flash::EcmaValue;

    let rc = crate::graph::unit_arena::must_rc(item);
    if rc.is_simple_value() && implicit_coerce.is_empty() {
        return item;
    }
    if !rc.is_compile_time() && !(!implicit_coerce.is_empty() && rc.is_converted_compile_time()) {
        return item;
    }
    let Some(result) = rc.get_result() else {
        return item;
    };
    let converted = match implicit_coerce {
        "String" => EcmaValue::Str(result.to_string_value()),
        "Number" => EcmaValue::Number(result.to_number()),
        "int" => EcmaValue::Number(f64::from(result.to_int32())),
        "Boolean" => EcmaValue::Bool(result.to_boolean()),
        _ => result,
    };
    match &rc.base().dialect {
        Some(dialect) => {
            let converted_item = dialect.val_to_item(&converted);
            crate::graph::item_arena::alloc_current(dialect.copy_coerce(&**rc, converted_item))
        }
        None => item,
    }
}
