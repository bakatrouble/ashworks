// SPDX-License-Identifier: LGPL-3.0-or-later
//! `CloneSpriteActionItem` (split of `print_items` for the
//! <400-line layout limit).

use std::any::Any;

use ash_ast::as2::ast::{Expr as As2Expr, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use crate::flash::action::model::action_item::{ActionItem, ActionItemBase};

use super::needed;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// Clone sprite (Java `CloneSpriteActionItem`): prints
/// `duplicateMovieClip(target, source, depth)`.
#[derive(Debug)]
pub struct CloneSpriteActionItem {
    action_item: ActionItemBase,
    /// Source operand (Java `source`).
    pub source: ItemId,
    /// Target operand (Java `target`).
    pub target: ItemId,
    /// Depth operand (Java `depth`).
    pub depth: ItemId,
}

impl CloneSpriteActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            source: arena.copy_subtree(self.source),
            target: arena.copy_subtree(self.target),
            depth: arena.copy_subtree(self.depth),
        }
    }
}

impl CloneSpriteActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            source: self.source,
            target: self.target,
            depth: self.depth,
        }
    }
}

impl CloneSpriteActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        source: ItemId,
        target: ItemId,
        depth: ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            source,
            target,
            depth,
        }
    }
}

impl GraphTargetItem for CloneSpriteActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&self, self_id: ItemId) -> Option<ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.source);
        visitor.visit(self.target);
        visitor.visit(self.depth);
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        needed(
            self,
            &[
                must_rc(self.source),
                must_rc(self.target),
                must_rc(self.depth),
            ],
        )
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let args: Vec<As2Expr> = [self.target, self.source, self.depth]
            .iter()
            .map(|id| {
                with_item(*id, |item| item.tokens(local_data))
                    .map_or_else(|| As2Expr::placeholder(String::new()), ItemTokens::expr_as2)
            })
            .collect();
        ItemTokens::as2_expr(As2Spanned::new(
            As2Span::default(),
            As2ExprKind::Call {
                name: Box::new(As2Expr::ident("duplicateMovieClip")),
                args,
            },
        ))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        match other.as_any().downcast_ref::<CloneSpriteActionItem>() {
            Some(other_item) => {
                with_item(self.source, |item| {
                    item.item_equals(&must_rc(other_item.source))
                })
                .unwrap_or_default()
                    && with_item(self.target, |item| {
                        item.item_equals(&must_rc(other_item.target))
                    })
                    .unwrap_or_default()
                    && with_item(self.depth, |item| {
                        item.item_equals(&must_rc(other_item.depth))
                    })
                    .unwrap_or_default()
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &ItemRc) -> bool {
        match other.as_any().downcast_ref::<CloneSpriteActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.source, other_item.source)
                    && objects_value_equals(self.target, other_item.target)
                    && objects_value_equals(self.depth, other_item.depth)
            }
            None => false,
        }
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl ActionItem for CloneSpriteActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for CloneSpriteActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
