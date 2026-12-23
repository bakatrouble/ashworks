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

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY};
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

    let mut head: Option<String> = None;
    if !empty {
        let object_tokens = object_rc.tokens(local_data);
        let renders_empty = object_tokens.renders_empty();
        if object_rc.get_precedence() > PRECEDENCE_PRIMARY
            || object_rc
                .as_any()
                .downcast_ref::<IntegerValueAvm2Item>()
                .is_some()
        {
            let object_tokens = object_tokens.render_as3();
            head = Some(format!("({object_tokens})"));
        } else if renders_empty {
            empty = true;
        } else {
            head = Some(object_tokens.render_as3());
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
    head: Option<String>,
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
        let base = head_expr(head.as_deref());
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
            operator,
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
    let full_toks = full
        .tokens_full(
            local_data,
            true,
            return_type_rc.as_any().downcast_ref::<TypeItem>(),
            is_static,
        )
        .render_as3();
    if operator_toks.is_empty() || null_condition {
        let head: String = head.unwrap_or_default();
        return ItemTokens::as3_expr(ItemTokens::as3_parsed(&format!(
            "{head}{operator_toks}{full_toks}"
        )));
    }
    let base = head_expr(head.as_deref());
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

/// Head text as an expression (empty placeholder when
/// absent).
fn head_expr(head: Option<&str>) -> As3Expr {
    match head {
        Some(text) => ItemTokens::as3_parsed(text),
        None => As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
    }
}

/// Attribute QName branch of
/// [`full_multiname_property_tokens`].
fn attribute_qname_tokens(
    full: &FullMultinameAvm2Item,
    head: Option<String>,
    operator: &str,
    null_condition: bool,
    constants: Option<&Avm2ConstantPool>,
    local_data: &LocalData,
    namespace: ItemId,
) -> ItemTokens {
    let multiname_index = full.multiname_index;
    // E4X namespace qualifiers cannot contain
    // property expressions such as
    // this.xmlNamespace. A QName keeps the runtime
    // namespace and also works for attribute
    // assignment and deletion.
    let name_toks: String = if let Some(name_item) = &full.name {
        with_item(*name_item, |item| item.tokens(local_data))
            .unwrap_or_default()
            .render_as3()
    } else {
        let name_index = constants.map_or(-1, |pool| pool.multiname_name_index(multiname_index));
        let text = match name_index.cmp(&0) {
            std::cmp::Ordering::Greater => {
                constants.map_or_else(String::new, |pool| pool.get_string(name_index))
            }
            std::cmp::Ordering::Equal => "*".to_string(),
            std::cmp::Ordering::Less => String::new(),
        };
        StringAvm2Item::new(None, None, text)
            .tokens(local_data)
            .render_as3()
    };
    if null_condition {
        let head: String = head.unwrap_or_default();
        return ItemTokens::as3_expr(ItemTokens::as3_parsed(&format!(
            "{head}{operator}@[new QName({},{name_toks})]",
            with_item(namespace, |item| item.tokens(local_data))
                .unwrap_or_default()
                .render_as3()
        )));
    }
    let base = head_expr(head.as_deref());
    let ns_expr = with_item(namespace, |item| item.tokens(local_data)).map_or_else(
        || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
        ItemTokens::expr_as3,
    );
    let name_expr = ItemTokens::as3_parsed(&name_toks);
    let qname_new = As3Expr::spanless(As3ExprKind::New {
        callee: Box::new(As3Expr::spanless(As3ExprKind::Ident(
            ash_ids::Symbol::intern("QName"),
        ))),
        args: vec![ns_expr, name_expr],
    });
    let selector = Selector::spanless(SelectorKind::Qualified(Qualified {
        qualifier: None,
        name: None,
        computed: Some(Box::new(qname_new)),
        is_attr: true,
    }));
    ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Member {
        base: Box::new(base),
        selector,
    }))
}
