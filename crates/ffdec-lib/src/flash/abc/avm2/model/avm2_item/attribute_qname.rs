// SPDX-License-Identifier: LGPL-3.0-or-later
//! Attribute-QName branch of `format_property`
//! (split for the layout limit).

use ash_ast::as3::ast::{
    Expr as As3Expr, ExprKind as As3ExprKind, Qualified, Selector, SelectorKind,
};

use crate::graph::graph_target_item::GraphTargetItem;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;

use crate::graph::item_arena::{ItemId, with_item};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};

/// Attribute QName branch of
/// [`full_multiname_property_tokens`].
pub fn attribute_qname_tokens(
    full: &FullMultinameAvm2Item,
    head: Option<As3Expr>,
    null_condition: bool,
    constants: Option<&Avm2ConstantPool>,
    shared: &SharedContext,
    state: &RenderState,
    namespace: ItemId,
) -> ItemTokens {
    let multiname_index = full.multiname_index;
    // E4X namespace qualifiers cannot contain
    // property expressions such as
    // this.xmlNamespace. A QName keeps the runtime
    // namespace and also works for attribute
    // assignment and deletion.
    let name_toks: String = if let Some(name_item) = &full.name {
        with_item(*name_item, |item| item.tokens(shared, state))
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
            .tokens(shared, state)
            .render_as3()
    };
    if null_condition {
        let ns_expr = with_item(namespace, |item| item.tokens(shared, state)).map_or_else(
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
        return ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Member {
            base: Box::new(
                head.unwrap_or_else(|| As3Expr::spanless(As3ExprKind::Placeholder(String::new()))),
            ),
            selector: Selector::spanless(SelectorKind::NullCond(Box::new(
                SelectorKind::Qualified(Qualified {
                    qualifier: None,
                    name: None,
                    computed: Some(Box::new(qname_new)),
                    is_attr: true,
                }),
            ))),
        }));
    }
    let base = head.unwrap_or_else(|| As3Expr::spanless(As3ExprKind::Placeholder(String::new())));
    let ns_expr = with_item(namespace, |item| item.tokens(shared, state)).map_or_else(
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
