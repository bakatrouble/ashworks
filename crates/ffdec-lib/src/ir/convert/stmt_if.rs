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
    let swap = v.on_true.is_empty() && !v.on_false.is_empty();
    let unwrap_not = v.on_true.is_empty() && v.on_false.is_empty();
    let arena_cell = crate::graph::item_arena::current_arena();
    let inverted: Option<Box<dyn GraphTargetItem>> = if swap {
        crate::graph::item_arena::with_item(v.expression, |item| item.invert(None, v.expression))
            .map(crate::graph::item_arena::clone_id)
    } else {
        None
    };
    let original: Option<Box<dyn GraphTargetItem>> = if unwrap_not {
        crate::graph::item_arena::with_item(v.expression, |item| {
            item.as_any()
                .downcast_ref::<NotItem>()
                .and_then(NotItem::get_original)
                .map(crate::graph::item_arena::clone_id)
        })
        .flatten()
    } else {
        None
    };
    let cond = if let Some(inv) = &inverted {
        convert_expr(ctx, inv.as_ref())
    } else if let Some(orig) = &original {
        convert_expr(ctx, orig.as_ref())
    } else if let Some(arena) = &arena_cell {
        let rc = arena.borrow().get_rc(v.expression);
        convert_expr(ctx, &**rc)
    } else {
        let fallback = crate::graph::type_item::TypeItem::unbounded_boxed();
        convert_expr(ctx, fallback.as_ref())
    };
    let (then_ids, else_ids) = if swap {
        (&v.on_false, &v.on_true)
    } else {
        (&v.on_true, &v.on_false)
    };
    let convert_ids =
        |ctx: &mut ConvertCtx<'_>, ids: &[crate::graph::item_arena::ItemId]| match &arena_cell {
            Some(arena) => {
                let rcs: Vec<crate::graph::item_arena::ItemRc> =
                    ids.iter().map(|id| arena.borrow().get_rc(*id)).collect();
                let refs: Vec<&dyn GraphTargetItem> = rcs.iter().map(|rc| &***rc).collect();
                convert_list(ctx, &refs)
            }
            None => Vec::new(),
        };
    let then_stmts = convert_ids(ctx, then_ids);
    let else_stmts = convert_ids(ctx, else_ids);
    let (on_true_part, on_false_part) = if swap {
        (v.on_false_part.clone(), v.on_true_part.clone())
    } else {
        (v.on_true_part.clone(), v.on_false_part.clone())
    };
    Stmt::If {
        cond,
        then_: then_stmts,
        els: else_stmts,
        decision_part: v.decision_part.clone(),
        on_true_part,
        on_false_part,
    }
}
