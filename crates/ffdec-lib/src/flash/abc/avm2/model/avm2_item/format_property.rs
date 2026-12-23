// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (split of `AVM2Item.java` at the printing seam):
//! `formatProperty`, `getShadowedTraitQualifier`,
//! `getLexicalPackagePropertyName`, `isIdentical`
//! (reference-walk helpers), `mustStayIntact1/2`.
//!
//! Java's `formatProperty` never uses its `this`
//! receiver, so it ports as a free function. Documented
//! stand-ins until their slices land:
//! `Configuration.as3QNameObfuscatedPropsInSquareBrackets`
//! is the shipped default `false` (see `super`);
//! `IdentifiersDeobfuscation.isValidName` is a stand-in
//! predicate (both callers are gated by the shipped
//! config default, where its result is overridden /
//! unreachable); highlight data and `allowWrapHere`
//! line-length wrapping are dropped by the plain-core
//! writer; the lexical
//! package property lookup runs when the caller
//! sets `LocalData.abc_index` (Java `abcIndex`)
//! and `getShadowedTraitQualifier`'s class/script
//! resolution runs over the in-tree ABC only; the
//! Java side effect
//! `fp.propertyName.property = false` is not applied
//! (printing takes `&self`); `mustStayIntact1` returns
//! false until `ExceptionAVM2Item` (clauses) ports.

use std::collections::HashSet;

use ash_ast::as3::ast::{
    Expr as As3Expr, ExprKind as As3ExprKind, Qualified, Selector, SelectorKind,
};

use super::attribute_qname::attribute_qname_tokens;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::graph::graph_target_item::PRECEDENCE_PRIMARY;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::type_item::TypeItem;

pub(crate) use super::identity::{through_duplicate_id, unwrap_local_reg_chain_id};

use super::format_property_parts::empty_property_tokens;

use super::AS3_QNAME_OBFUSCATED_PROPS_IN_SQUARE_BRACKETS;
use crate::flash::identifiers_deobfuscation::valid::is_valid_name;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::must_with_item;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;
use crate::ir::lower::names::member_selector;

/// AS3 name validity for square-bracket decisions
/// (Java `IdentifiersDeobfuscation.isValidName(true,
/// localName)`, FullMultinameAVM2Item.java:290;
/// delegated since 6e-93).
pub(crate) fn is_valid_as3_name(name: &str) -> bool {
    is_valid_name(true, name, &[])
}

/// Lexical package property name (Java
/// `getLexicalPackagePropertyName`,
/// AVM2Item.java:377-388): null without an
/// `abcIndex`; otherwise the lexical package
/// property from `AbcIndexing`, printable when
/// the last segment is fully qualified
/// (`toPrintableString` with SWF None + cloned
/// used set — see FindDefAVM2Item doc), else the
/// plain multiname name.
#[must_use]
pub fn get_lexical_package_property_name(
    multiname_index: i32,
    local_data: &LocalData,
) -> Option<String> {
    let abc_index = local_data.abc_index.as_ref()?;
    let abc = local_data.abc.as_ref()?;
    let package_property =
        abc_index.find_lexical_package_property(abc, local_data.script_index, multiname_index)?;
    let last = DottedChain::parse_with_suffix(Some(package_property.get_last()));
    if local_data.fully_qualified_names.contains(&last) {
        let mut used = local_data.used_deobfuscations.clone();
        return Some(package_property.to_printable_string(&mut used, None, true));
    }
    let constants = local_data.constants_avm2.as_ref()?;
    Some(constants.multiname_get_name(
        multiname_index,
        &local_data.used_deobfuscations,
        &[],
        false,
        true,
    ))
}

/// Formats `object.propertyName` (Java `formatProperty`).
/// The Java `HighlightData` payload and `allowWrapHere`
/// calls are dropped by the plain-core writer (see
/// module doc).
#[must_use]
pub fn format_property_tokens(
    object: ItemId,
    property_name: ItemId,
    local_data: &LocalData,
    is_static: bool,
    null_condition: bool,
) -> ItemTokens {
    let object_rc = must_rc(object);
    let mut empty = with_item(through_duplicate_id(object), |item| {
        item.as_any()
            .downcast_ref::<FindPropertyAvm2Item>()
            .is_some()
    })
    .unwrap_or_default();
    if let Some(reg) = object_rc.as_any().downcast_ref::<LocalRegAvm2Item>()
        && let Some(computed) = &reg.computed_value
    {
        let through = must_with_item(*computed, |item| item.get_through_not_compilable(*computed))
            .unwrap_or(*computed);
        if must_rc(through)
            .as_any()
            .downcast_ref::<FindPropertyAvm2Item>()
            .is_some()
        {
            empty = true;
        }
    }

    // Java rebinds propertyName to the findproperty's
    // own name item (and clears its `property` flag for
    // constructprop; the flag mutation is a printing
    // side effect on a shared item and is not applied in
    // the port — see module doc).
    let mut effective_name = property_name;
    let unwrapped = through_duplicate_id(object);
    let unwrapped_rc = must_rc(unwrapped);
    if let Some(fp) = unwrapped_rc.as_any().downcast_ref::<FindPropertyAvm2Item>()
        && must_rc(fp.property_name)
            .as_any()
            .downcast_ref::<FullMultinameAvm2Item>()
            .is_some()
    {
        effective_name = fp.property_name;
    }
    let effective_rc = must_rc(effective_name);

    let mut head: Option<As3Expr> = None;
    if !empty {
        let object_tokens = object_rc.tokens(local_data);
        let renders_empty = object_tokens.renders_empty();
        if object_rc.get_precedence() > PRECEDENCE_PRIMARY
            || object_rc
                .as_any()
                .downcast_ref::<IntegerValueAvm2Item>()
                .is_some()
        {
            head = Some(As3Expr::spanless(As3ExprKind::Paren(vec![
                object_tokens.expr_as3(),
            ])));
        } else if renders_empty {
            empty = true;
        } else {
            head = Some(object_tokens.expr_as3());
        }
    }

    if empty {
        return empty_property_tokens(local_data, &effective_rc, effective_name, is_static);
    }

    full_multiname_property_tokens(
        object,
        head,
        local_data,
        is_static,
        null_condition,
        &effective_rc,
    )
}

/// FullMultiname branch of [`format_property_tokens`].
fn full_multiname_property_tokens(
    object: ItemId,
    head: Option<As3Expr>,
    local_data: &LocalData,
    is_static: bool,
    null_condition: bool,
    effective_rc: &ItemRc,
) -> ItemTokens {
    let object_rc = must_rc(object);
    let Some(full) = effective_rc
        .as_any()
        .downcast_ref::<FullMultinameAvm2Item>()
    else {
        let base = head_expr(head);
        let computed = effective_rc.tokens(local_data).expr_as3();
        return ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Member {
            base: Box::new(base),
            selector: Selector::spanless(SelectorKind::Computed(Box::new(computed))),
        }));
    };
    let return_type = object_rc.return_type(object);
    let operator = if null_condition { "?." } else { "." };
    let multiname_index = full.multiname_index;
    let constants = local_data.constants_avm2.as_deref();
    let mut is_attribute = false;
    let mut is_valid_name = false;
    if let Some(constants) = constants
        && multiname_index >= 0
        && multiname_index < constants.get_multiname_count()
    {
        is_attribute = constants.multiname_is_attribute(multiname_index);
        let (local_name, _) = constants.multiname_get_name_and_custom_namespace(
            multiname_index,
            &HashSet::new(),
            &[],
            true,
            true,
            local_data.script_index,
        );
        if local_name == "*" {
            is_valid_name = true;
        }
        if is_attribute {
            is_valid_name = true;
        }
        if !constants
            .multiname_namespace_suffix(multiname_index)
            .is_empty()
        {
            is_valid_name = true;
        }
        if is_valid_as3_name(&local_name) {
            is_valid_name = true;
        }
    } else {
        // Java dereferences constantsAvm2; the port
        // keeps the out-of-range valid-name outcome.
        is_valid_name = true;
    }
    if !AS3_QNAME_OBFUSCATED_PROPS_IN_SQUARE_BRACKETS {
        is_valid_name = true;
    }

    if is_attribute && let Some(namespace) = &full.namespace {
        return attribute_qname_tokens(
            full,
            head,
            null_condition,
            constants,
            local_data,
            *namespace,
        );
    }

    // x[name] needs no dot, but x.ns::[name] and
    // x.@[name] do.
    let operator_toks: String =
        if is_valid_name && (full.name.is_none() || full.namespace.is_some() || is_attribute) {
            operator.to_string()
        } else {
            String::new()
        };
    let return_type_rc = must_rc(return_type);
    let full_tokens = full.tokens_full(
        local_data,
        true,
        return_type_rc.as_any().downcast_ref::<TypeItem>(),
        is_static,
    );
    let full_toks = full_tokens.render_as3();
    if operator_toks.is_empty() || null_condition {
        return operator_member(
            head,
            operator_toks.is_empty(),
            null_condition,
            full_tokens,
            &full_toks,
        );
    }
    let base = head_expr(head);
    let selector_kind = member_selector(&full_toks, true).unwrap_or_else(|| {
        SelectorKind::Qualified(Qualified {
            qualifier: None,
            name: None,
            computed: Some(Box::new(ItemTokens::as3_parsed(&full_toks))),
            is_attr: false,
        })
    });
    ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Member {
        base: Box::new(base),
        selector: Selector::spanless(selector_kind),
    }))
}

/// Operator-form member: bracket-computed when the
/// operator is empty, null-conditional wrapping of the
/// plain selector otherwise.
fn operator_member(
    head: Option<As3Expr>,
    operator_empty: bool,
    null_condition: bool,
    full_tokens: ItemTokens,
    full_toks: &str,
) -> ItemTokens {
    if operator_empty {
        let inner = match full_tokens.expr_as3().kind {
            As3ExprKind::Array(items) if items.len() == 1 => items
                .into_iter()
                .next()
                .unwrap_or_else(|| As3Expr::spanless(As3ExprKind::Placeholder(String::new()))),
            other => As3Expr::spanless(other),
        };
        return ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Member {
            base: Box::new(head_expr(head)),
            selector: Selector::spanless(SelectorKind::Computed(Box::new(inner))),
        }));
    }
    let kind = member_selector(full_toks, true).unwrap_or_else(|| {
        SelectorKind::Qualified(Qualified {
            qualifier: None,
            name: None,
            computed: Some(Box::new(ItemTokens::as3_parsed(full_toks))),
            is_attr: false,
        })
    });
    let kind = if null_condition {
        SelectorKind::NullCond(Box::new(kind))
    } else {
        kind
    };
    ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Member {
        base: Box::new(head_expr(head)),
        selector: Selector::spanless(kind),
    }))
}

/// Head expression (empty placeholder when absent).
fn head_expr(head: Option<As3Expr>) -> As3Expr {
    head.unwrap_or_else(|| As3Expr::spanless(As3ExprKind::Placeholder(String::new())))
}
