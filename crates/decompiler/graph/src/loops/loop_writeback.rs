// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop-item write-back helpers of `handleLoop` (split of
//! `Graph.java`; step-7 flip onto `StmtList`).

use crate::ir::Stmt;
use crate::ir::print_arena::StmtList;
use crate::item_arena::ItemId;
use crate::item_arena::with_item;

pub fn put_back_loop_item(ret: &StmtList, index: usize, loop_item: Option<&Stmt>) {
    if let Some(item) = loop_item {
        ret.borrow_mut().add_at(index, item.clone());
    }
}

pub fn write_back_commands(ret: &StmtList, commands: Vec<Stmt>) {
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

/// Whether an item is a logical-op item (Java `instanceof
/// LogicalOpItem`; concrete implementors enumerated).
/// Legacy-item version retained for not-yet-flipped
/// consumers (deleted in S4).
#[must_use]
pub fn is_logical_op_item(item_id: ItemId) -> bool {
    use crate::model::and_or_items::AndItem;
    use crate::model::and_or_items::OrItem;
    use crate::model::false_item::FalseItem;
    use crate::model::not_item::NotItem;
    use crate::model::true_item::TrueItem;

    with_item(item_id, |item| {
        item.as_item::<TrueItem>().is_some()
            || item.as_item::<FalseItem>().is_some()
            || item.as_item::<NotItem>().is_some()
            || item.as_item::<AndItem>().is_some()
            || item.as_item::<OrItem>().is_some()
    })
    .unwrap_or_default()
}
