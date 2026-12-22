// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop-item write-back helpers of `handleLoop` (split of
//! `Graph.java`; step-7 flip onto `StmtList`).

use crate::graph::graph::GraphContext;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::with_item;
use crate::ir::Stmt;
use crate::ir::print_arena::StmtList;

impl GraphContext {
    pub(crate) fn put_back_loop_item(ret: &StmtList, index: usize, loop_item: Option<&Stmt>) {
        if let Some(item) = loop_item {
            ret.borrow_mut().add_at(index, item.clone());
        }
    }

    pub(crate) fn write_back_commands(ret: &StmtList, commands: Vec<Stmt>) {
        let mut borrowed = ret.borrow_mut();
        let Some(index) = borrowed
            .items()
            .iter()
            .rposition(|item| matches!(item, Stmt::UniversalLoop { .. }))
        else {
            return;
        };
        let mut stmt = borrowed.remove_at(index);
        if let Stmt::UniversalLoop { body, .. } = &mut stmt {
            *body = commands;
        }
        borrowed.add_at(index, stmt);
    }
}

/// Whether an item is a logical-op item (Java `instanceof
/// LogicalOpItem`; concrete implementors enumerated).
/// Legacy-item version retained for not-yet-flipped
/// consumers (deleted in S4).
pub(crate) fn is_logical_op_item(item_id: ItemId) -> bool {
    use std::any::TypeId;

    use crate::graph::model::and_or_items::AndItem;
    use crate::graph::model::and_or_items::OrItem;
    use crate::graph::model::false_item::FalseItem;
    use crate::graph::model::not_item::NotItem;
    use crate::graph::model::true_item::TrueItem;

    with_item(item_id, |item| {
        let type_id = item.as_any().type_id();
        type_id == TypeId::of::<TrueItem>()
            || type_id == TypeId::of::<FalseItem>()
            || type_id == TypeId::of::<NotItem>()
            || type_id == TypeId::of::<AndItem>()
            || type_id == TypeId::of::<OrItem>()
    })
    .unwrap_or_default()
}
