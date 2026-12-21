// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: if normalization (split of
//! `convert/stmt.rs`).

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::not_item::NotItem;

use super::stmt::convert_list;
use super::{ConvertCtx, convert_expr};
use crate::ir::Stmt;

/// Java `IfItem.appendTo` branch selection applied once
/// at conversion (if_item.rs): empty-then swaps and
/// inverts the condition; empty-both unwraps `NotItem`.
pub(super) fn convert_if(ctx: &mut ConvertCtx<'_>, v: &IfItem) -> Stmt {
    // Java IfItem.appendTo branch selection (if_item.rs):
    // empty-then swaps + inverts; empty-both unwraps Not.
    let inverted = if v.on_true.is_empty() && !v.on_false.is_empty() {
        Some(v.expression.invert(None))
    } else {
        None
    };
    let original = if v.on_true.is_empty() && v.on_false.is_empty() {
        v.expression
            .as_any()
            .downcast_ref::<NotItem>()
            .and_then(NotItem::get_original)
            .map(GraphTargetItem::clone_box)
    } else {
        None
    };
    let (cond_item, then_items, else_items): (
        &dyn GraphTargetItem,
        Vec<&dyn GraphTargetItem>,
        Vec<&dyn GraphTargetItem>,
    ) = if let Some(inv) = &inverted {
        (
            inv.as_ref(),
            v.on_false.iter().map(std::convert::AsRef::as_ref).collect(),
            v.on_true.iter().map(std::convert::AsRef::as_ref).collect(),
        )
    } else if let Some(orig) = &original {
        (
            orig.as_ref(),
            v.on_true.iter().map(std::convert::AsRef::as_ref).collect(),
            v.on_false.iter().map(std::convert::AsRef::as_ref).collect(),
        )
    } else {
        (
            v.expression.as_ref(),
            v.on_true.iter().map(std::convert::AsRef::as_ref).collect(),
            v.on_false.iter().map(std::convert::AsRef::as_ref).collect(),
        )
    };
    let (on_true_part, on_false_part) = if inverted.is_some() {
        (v.on_false_part.clone(), v.on_true_part.clone())
    } else {
        (v.on_true_part.clone(), v.on_false_part.clone())
    };
    Stmt::If {
        cond: convert_expr(ctx, cond_item),
        then_: convert_list(ctx, &then_items),
        els: convert_list(ctx, &else_items),
        decision_part: v.decision_part.clone(),
        on_true_part,
        on_false_part,
    }
}
