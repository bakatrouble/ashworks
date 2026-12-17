// SPDX-License-Identifier: LGPL-3.0-or-later
//! `appendTry` implicit-coerce insertion of
//! `GraphTargetItem` (split of `GraphTargetItem.java`
//! at the free-function seam; the trait defaults in
//! `mod.rs` delegate here). Also hosts the
//! `getResultAsBoolean`/`getResultAsString` evaluation
//! defaults (:751-762). The fns are generic over the
//! item type so trait defaults pass `self` without
//! cloning — `appendTo` side effects on item Cells
//! (loop-label state) must land on the real item.

use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::unbounded_type_item::UnboundedTypeItem;
use crate::graph::type_item::TypeItem;

/// Java `appendTry(writer, localData, implicitCoerce,
/// noParenthesis)` (GraphTargetItem.java:551-582): in AS3
/// (`localData.abc != null`) a mismatched known return type
/// wraps the item in a `ConvertAVM2Item` to the coerced
/// type. The `simplify(implicitCoerce)` branch
/// (GraphTargetItem.java:572) then runs on the (possibly
/// wrapped) item only when
/// `Configuration.simplifyExpressions` is set (shipped
/// default false, Configuration.java:647-650; gate landed
/// FLEX-229 — at the default the branch is inert and the
/// item prints in place, preserving `appendTo` side
/// effects on the real item).
pub fn append_try_coerce<T: GraphTargetItem + ?Sized>(
    item: &T,
    writer: &mut GraphTextWriter,
    local_data: &LocalData,
    implicit_coerce: &str,
    no_parenthesis: bool,
) {
    const NUMBER_TYPES: [&str; 3] = ["int", "uint", "Number"];
    let mut wrapped: Option<Box<dyn GraphTargetItem>> = None;
    if !implicit_coerce.is_empty() && local_data.abc.is_some() {
        let return_type = item.return_type();
        let type_any = return_type.as_any();
        let is_unbounded = type_any.downcast_ref::<UnboundedTypeItem>().is_some();
        let return_type_str = type_any
            .downcast_ref::<TypeItem>()
            .map_or_else(String::new, |item| item.full_type_name.to_string());
        let both_number = NUMBER_TYPES.contains(&implicit_coerce)
            && NUMBER_TYPES.contains(&return_type_str.as_str());
        let boolean_of_non_function = implicit_coerce == "Boolean" && return_type_str != "Function";
        if !is_unbounded
            && implicit_coerce != return_type_str
            && !both_number
            && !boolean_of_non_function
        {
            wrapped = Some(Box::new(ConvertAvm2Item::new(
                None,
                None,
                item.clone_box(),
                Box::new(TypeItem::from_name(Some(implicit_coerce))),
            )));
        }
    }
    // Java: `if (!implicitCoerce.isEmpty() &&
    // Configuration.simplifyExpressions.get())
    // t = t.simplify(implicitCoerce);` on the possibly
    // wrapped item (GraphTargetItem.java:572-574).
    let simplify =
        !implicit_coerce.is_empty() && crate::flash::configuration::simplify_expressions();
    match &wrapped {
        Some(convert) => {
            if simplify {
                let simplified = convert.simplify(implicit_coerce);
                if no_parenthesis {
                    simplified.append_no_parenthesis(writer, local_data);
                } else {
                    simplified.append_to(writer, local_data);
                }
            } else if no_parenthesis {
                convert.append_no_parenthesis(writer, local_data);
            } else {
                convert.append_to(writer, local_data);
            }
        }
        None => {
            if simplify {
                let simplified = item.simplify(implicit_coerce);
                if no_parenthesis {
                    simplified.append_no_parenthesis(writer, local_data);
                } else {
                    simplified.append_to(writer, local_data);
                }
            } else if no_parenthesis {
                item.append_no_parenthesis(writer, local_data);
            } else {
                item.append_to(writer, local_data);
            }
        }
    }
}

/// Java 2-arg `appendTry` (GraphTargetItem.java:538-540):
/// delegates to the 4-arg form with empty coerce.
pub fn append_try<T: GraphTargetItem + ?Sized>(
    item: &T,
    writer: &mut GraphTextWriter,
    local_data: &LocalData,
) {
    append_try_coerce(item, writer, local_data, "", false);
}

/// Java final `toStringBoolean` (GraphTargetItem.java:410-412).
pub fn to_string_boolean<T: GraphTargetItem + ?Sized>(
    item: &T,
    writer: &mut GraphTextWriter,
    local_data: &LocalData,
) {
    // Dispatch through the trait method so per-item
    // overrides (e.g. NotItem elision) fire; the default
    // impl delegates back to the free fn above.
    item.append_try_coerce(writer, local_data, "Boolean", false);
}

/// Java `getResultAsBoolean` default
/// (GraphTargetItem.java:760-762).
#[must_use]
pub fn result_as_boolean<T: GraphTargetItem + ?Sized>(item: &T) -> bool {
    item.get_result().is_some_and(|value| value.to_boolean())
}

/// Java `getResultAsString` default
/// (GraphTargetItem.java:751-753): `EcmaScript.toString`
/// of the result (`null` result -> `"null"`).
#[must_use]
pub fn result_as_string<T: GraphTargetItem + ?Sized>(item: &T) -> String {
    item.get_result()
        .map_or_else(|| "null".to_string(), |value| value.to_string_value())
}
