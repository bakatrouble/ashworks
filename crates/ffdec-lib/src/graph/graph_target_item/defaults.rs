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
use std::rc::Rc;

use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::flash::source_generator_local_data::SourceGeneratorLocalData;
use crate::graph::compilation_exception::CompilationException;
use crate::graph::graph_source_item::GraphSourceItem;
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
    match &item.base().value {
        Some(value) => value
            .get_first_part()
            .or_else(|| item.base().first_part.clone()),
        None => item.base().first_part.clone(),
    }
}

/// Visit base value (Java `visit` base semantics).
pub(crate) fn visit_children<T: GraphTargetItem + ?Sized>(
    item: &T,
    visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
) {
    if let Some(value) = &item.base().value {
        visitor.visit(value.as_ref());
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
fn return_type_name(item: &dyn GraphTargetItem) -> String {
    match item.as_any().downcast_ref::<TypeItem>() {
        Some(type_item) => {
            type_item
                .full_type_name
                .to_string_with(&mut HashSet::new(), None, true, true, false)
        }
        None => String::new(),
    }
}

fn apply_append<T: GraphTargetItem + ?Sized>(
    target: &T,
    writer: &mut GraphTextWriter,
    local_data: &LocalData,
    no_parenthesis: bool,
) {
    if no_parenthesis {
        target.append_no_parenthesis(writer, local_data);
    } else {
        target.append_to(writer, local_data);
    }
}

/// Whether the implicit-coerce wrap applies (Java
/// `appendTry` 4-arg type check, GraphTargetItem.java:552-562).
fn needs_coerce<T: GraphTargetItem + ?Sized>(
    target: &T,
    local_data: &LocalData,
    implicit_coerce: &str,
) -> bool {
    !implicit_coerce.is_empty() && local_data.abc.is_some() && {
        let return_type = target.return_type();
        let unbounded = return_type
            .as_any()
            .downcast_ref::<UnboundedTypeItem>()
            .is_some();
        let return_type_str = return_type_name(return_type.as_ref());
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
pub(crate) fn try_with_tokens<T: GraphTargetItem + ?Sized>(
    target: &T,
    local_data: &LocalData,
    implicit_coerce: &str,
    no_parenthesis: bool,
) -> crate::graph::item_tokens::ItemTokens {
    let wrapped: Option<Box<dyn GraphTargetItem>> =
        if needs_coerce(target, local_data, implicit_coerce) {
            Some(Box::new(ConvertAvm2Item::new(
                None,
                None,
                target.clone_box(),
                Box::new(TypeItem::from_name(Some(implicit_coerce))),
            )))
        } else {
            None
        };
    let simplified: Option<Box<dyn GraphTargetItem>> =
        if !implicit_coerce.is_empty() && crate::flash::configuration::simplify_expressions() {
            Some(match &wrapped {
                Some(wrapped_item) => wrapped_item.simplify(implicit_coerce),
                None => target.simplify(implicit_coerce),
            })
        } else {
            None
        };
    if let Some(simplified) = &simplified {
        apply_tokens(simplified.as_ref(), local_data, no_parenthesis)
    } else if let Some(wrapped) = &wrapped {
        apply_tokens(wrapped.as_ref(), local_data, no_parenthesis)
    } else {
        apply_tokens(target, local_data, no_parenthesis)
    }
}

/// Full `appendTry` (Java GraphTargetItem.java:552-586):
/// AS3 implicit-coerce insertion wraps the item in a
/// `ConvertAVM2Item` when the declared target type is
/// unrelated (numeric-family and Boolean-to-non-Function
/// exemptions), then the optional simplify pass
/// (`Configuration.simplifyExpressions`, shipped default
/// false), then plain `appendTo`.
pub(crate) fn append_try_with<T: GraphTargetItem + ?Sized>(
    target: &T,
    writer: &mut GraphTextWriter,
    local_data: &LocalData,
    implicit_coerce: &str,
    no_parenthesis: bool,
) {
    let wrapped: Option<Box<dyn GraphTargetItem>> =
        if needs_coerce(target, local_data, implicit_coerce) {
            Some(Box::new(ConvertAvm2Item::new(
                None,
                None,
                target.clone_box(),
                Box::new(TypeItem::from_name(Some(implicit_coerce))),
            )))
        } else {
            None
        };
    let simplified: Option<Box<dyn GraphTargetItem>> =
        if !implicit_coerce.is_empty() && crate::flash::configuration::simplify_expressions() {
            Some(match &wrapped {
                Some(wrapped_item) => wrapped_item.simplify(implicit_coerce),
                None => target.simplify(implicit_coerce),
            })
        } else {
            None
        };
    if let Some(simplified) = &simplified {
        apply_append(simplified.as_ref(), writer, local_data, no_parenthesis);
    } else if let Some(wrapped) = &wrapped {
        apply_append(wrapped.as_ref(), writer, local_data, no_parenthesis);
    } else {
        apply_append(target, writer, local_data, no_parenthesis);
    }
}

/// Invert default (Java `invert`, wrap in
/// `NotItem`).
pub(super) fn invert(
    item: &dyn GraphTargetItem,
    src: Option<Rc<dyn GraphSourceItem>>,
) -> Box<dyn GraphTargetItem> {
    Box::new(NotItem::new(
        item.base().dialect.clone(),
        src,
        item.base().line_start_item.clone(),
        item.clone_box(),
    ))
}

/// `toSourceIgnoreReturnValue` default (Java:
/// discard-value generation when a return
/// value exists, else plain `toSource`).
pub(super) fn to_source_ignore_return_value(
    item: &dyn GraphTargetItem,
    local_data: &mut SourceGeneratorLocalData,
    generator: &mut dyn SourceGenerator,
) -> Result<Vec<Rc<dyn GraphSourceItem>>, CompilationException> {
    if !item.has_return_value() {
        return item.to_source(local_data, generator);
    }
    generator.generate_discard_value(local_data, item)
}
