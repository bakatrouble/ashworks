// SPDX-License-Identifier: LGPL-3.0-or-later
//! Construct-definition printing (split of
//! `format_property` at the construct seam): the
//! `getDefinitionByName` form shared by
//! `ConstructAVM2Item` / `ConstructPropAVM2Item`.

use ash_ast::as3::ast::{BinOp, Expr as As3Expr, ExprKind as As3ExprKind};

use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};

/// Token-tree `getDefinitionByName` construct form when
/// the multiname is a runtime-name multiname with a
/// single namespace (Java `ConstructAVM2Item` /
/// `ConstructPropAVM2Item` `isGetDefinition` branch);
/// `None` when the form does not apply (returns whether
/// the form was printed in the writer version). A missing
/// runtime name item (Java NPE) prints nothing extra.
pub(crate) fn get_definition_by_name_tokens(
    fm: &FullMultinameAvm2Item,
    shared: &SharedContext,
    state: &RenderState,
) -> Option<ItemTokens> {
    use ash_abc_core::constant_pool::Multiname;

    if fm.multiname_index <= 0 {
        return None;
    }
    let constants = shared.constants_avm2.as_deref()?;
    let Some(Multiname::MultinameL { ns_set }) = constants.get_multiname(fm.multiname_index) else {
        return None;
    };
    if constants
        .namespace_set(i32::try_from(*ns_set).unwrap_or(i32::MAX))
        .len()
        != 1
    {
        return None;
    }
    let callee = if state.fully_qualified_names.iter().any(|qualified| {
        *qualified == DottedChain::parse_no_suffix(Some("flash.utils.getDefinitionByName"))
    }) {
        "flash.utils.getDefinitionByName"
    } else {
        "getDefinitionByName"
    };
    let prefix_name: Option<String> = constants
        .multiname_single_namespace(fm.multiname_index)
        .and_then(|(_, name_index)| {
            let nname = if name_index == 0 {
                String::new()
            } else {
                constants
                    .namespace_name_by_name_index(name_index)
                    .to_raw_string()
            };
            if nname.is_empty() { None } else { Some(nname) }
        });
    let name_expr = fm.name.map_or_else(
        || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
        |__value_id| {
            with_item(__value_id, |name| name.tokens(shared, state)).map_or_else(
                || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
                ItemTokens::expr_as3,
            )
        },
    );
    let arg = match prefix_name {
        Some(ns) => As3Expr::spanless(As3ExprKind::Binary {
            op: BinOp::Add,
            left: Box::new(As3Expr::spanless(As3ExprKind::Str(ns))),
            right: Box::new(name_expr),
        }),
        None => name_expr,
    };
    let call = As3Expr::spanless(As3ExprKind::Call {
        callee: Box::new(ItemTokens::as3_parsed(callee)),
        args: vec![arg],
    });
    Some(ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Paren(
        vec![call],
    ))))
}
