// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trait-default free functions split from
//! `graph_target_item` for the layout limit:
//! `appendTry` coerce insertion (Java
//! GraphTargetItem.java:551-582), plus the
//! `invert`/`toSourceIgnoreReturnValue`
//! default bodies. Generic over the item type so
//! trait defaults pass `self` uncloned (Cell
//! label-flag identity, 6e-114/).

use std::collections::HashSet;

use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::source_generator_local_data::SourceGeneratorLocalData;
use crate::graph::compilation_exception::CompilationException;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::unbounded_type_item::UnboundedTypeItem;
use crate::graph::source_generator::SourceGenerator;
use crate::graph::type_item::TypeItem;

use super::GraphTargetItem;

/// First graph part (Java `getFirstPart`): wrapped
/// value's first part, falling back to own `firstPart`.
pub(crate) fn first_part<T: GraphTargetItem + ?Sized>(
    item: &T,
) -> Option<crate::graph::graph_part::GraphPartRef> {
    match item.base().value {
        Some(value_id) => crate::graph::item_arena::with_item(value_id, |v| v.get_first_part())
            .flatten()
            .or_else(|| item.base().first_part.clone()),
        None => item.base().first_part.clone(),
    }
}

/// Visit base value (Java `visit` base semantics).
pub(crate) fn visit_children<T: GraphTargetItem + ?Sized>(
    item: &T,
    visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
) {
    if let Some(value_id) = item.base().value {
        visitor.visit(value_id);
    }
}

/// Numeric family type names (Java
/// `numberTypes` list, GraphTargetItem.java:558).
const NUMBER_TYPES: [&str; 3] = ["int", "uint", "Number"];

/// Raw type-name string of a return-type item
/// (Java `returnType().toString()` —
/// `TypeItem.toString` is `fullTypeName.toRawString()`,
/// TypeItem.java:200-202); empty for non-type
/// items (callers guard unbounded separately).
fn return_type_name(item_id: crate::graph::item_arena::ItemId) -> String {
    crate::graph::item_arena::with_item(item_id, |item| {
        match item.as_any().downcast_ref::<TypeItem>() {
            Some(type_item) => type_item.full_type_name.to_string_with(
                &mut HashSet::new(),
                None,
                true,
                true,
                false,
            ),
            None => String::new(),
        }
    })
    .unwrap_or_default()
}

/// Whether the implicit-coerce wrap applies (Java
/// `appendTry` 4-arg type check, GraphTargetItem.java:552-562).
fn needs_coerce(
    target_id: crate::graph::item_arena::ItemId,
    local_data: &LocalData,
    implicit_coerce: &str,
) -> bool {
    !implicit_coerce.is_empty() && local_data.abc.is_some() && {
        let Some(return_type) =
            crate::graph::item_arena::with_item(target_id, |target| target.return_type(target_id))
        else {
            return false;
        };
        let unbounded = crate::graph::unit_arena::must_rc(return_type)
            .as_any()
            .downcast_ref::<UnboundedTypeItem>()
            .is_some();
        let return_type_str = return_type_name(return_type);
        !(unbounded
            || implicit_coerce == return_type_str
            || (NUMBER_TYPES.contains(&implicit_coerce)
                && NUMBER_TYPES.contains(&return_type_str.as_str()))
            || (implicit_coerce == "Boolean" && return_type_str != "Function"))
    }
}

fn apply_tokens<T: GraphTargetItem + ?Sized>(
    target: &T,
    local_data: &LocalData,
    no_parenthesis: bool,
) -> crate::graph::item_tokens::ItemTokens {
    if no_parenthesis {
        target.tokens_no_parenthesis(local_data)
    } else {
        target.tokens(local_data)
    }
}

/// Token-tree `appendTry` funnel (mirror of
/// [`append_try_with`] over [`GraphTargetItem::tokens`]).
#[expect(clippy::expect_used, reason = "unit arena installed by callers")]
pub(crate) fn try_with_tokens(
    target_id: crate::graph::item_arena::ItemId,
    local_data: &LocalData,
    implicit_coerce: &str,
    no_parenthesis: bool,
) -> crate::graph::item_tokens::ItemTokens {
    let wrapped: Option<crate::graph::item_arena::ItemId> =
        if needs_coerce(target_id, local_data, implicit_coerce) {
            Some(crate::graph::item_arena::alloc_current(Box::new(
                ConvertAvm2Item::new(
                    None,
                    None,
                    target_id,
                    crate::graph::item_arena::alloc_current(Box::new(TypeItem::from_name(Some(
                        implicit_coerce,
                    )))),
                ),
            )))
        } else {
            None
        };
    let simplified: Option<crate::graph::item_arena::ItemId> =
        if !implicit_coerce.is_empty() && crate::flash::configuration::simplify_expressions() {
            Some(match &wrapped {
                Some(wrapped_id) => crate::graph::item_arena::with_item(*wrapped_id, |item| {
                    item.simplify(implicit_coerce, *wrapped_id)
                })
                .expect("unit arena installed"),
                None => crate::graph::item_arena::with_item(target_id, |item| {
                    item.simplify(implicit_coerce, target_id)
                })
                .expect("unit arena installed"),
            })
        } else {
            None
        };
    if let Some(simplified) = simplified {
        apply_tokens(
            &**crate::graph::unit_arena::must_rc(simplified),
            local_data,
            no_parenthesis,
        )
    } else if let Some(wrapped) = wrapped {
        apply_tokens(
            &**crate::graph::unit_arena::must_rc(wrapped),
            local_data,
            no_parenthesis,
        )
    } else {
        apply_tokens(
            &**crate::graph::unit_arena::must_rc(target_id),
            local_data,
            no_parenthesis,
        )
    }
}

/// Invert default (Java `invert`, wrap in
/// `NotItem`).
pub(super) fn invert(
    item: crate::graph::item_arena::ItemId,
    src: Option<crate::graph::item_arena::SourceId>,
) -> crate::graph::item_arena::ItemId {
    let rc = crate::graph::unit_arena::must_rc(item);
    crate::graph::item_arena::alloc_current(Box::new(NotItem::new(
        rc.base().dialect.clone(),
        src,
        rc.base().line_start_item,
        item,
    )))
}

/// `toSourceIgnoreReturnValue` default (Java:
/// discard-value generation when a return
/// value exists, else plain `toSource`).
pub(super) fn to_source_ignore_return_value(
    item: crate::graph::item_arena::ItemId,
    local_data: &mut SourceGeneratorLocalData,
    generator: &mut dyn SourceGenerator,
) -> Result<Vec<crate::graph::item_arena::SourceId>, CompilationException> {
    let item_rc = crate::graph::unit_arena::must_rc(item);
    if !item_rc.has_return_value() {
        return item_rc.to_source(local_data, generator);
    }
    generator.generate_discard_value(local_data, item)
}
