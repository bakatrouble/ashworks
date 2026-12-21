// SPDX-License-Identifier: LGPL-3.0-or-later
//! `CloneSpriteActionItem` (split of `print_items` for the
//! <400-line layout limit).

use std::any::Any;
use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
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

/// Clone sprite (Java `CloneSpriteActionItem`): prints
/// `duplicateMovieClip(target, source, depth)`.
#[derive(Debug)]
pub struct CloneSpriteActionItem {
    action_item: ActionItemBase,
    /// Source operand (Java `source`).
    pub source: crate::graph::item_arena::ItemId,
    /// Target operand (Java `target`).
    pub target: crate::graph::item_arena::ItemId,
    /// Depth operand (Java `depth`).
    pub depth: crate::graph::item_arena::ItemId,
}

impl Clone for CloneSpriteActionItem {
    fn clone(&self) -> Self {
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
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        source: crate::graph::item_arena::ItemId,
        target: crate::graph::item_arena::ItemId,
        depth: crate::graph::item_arena::ItemId,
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

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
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
                &**crate::graph::unit_arena::must_rc(self.source),
                &**crate::graph::unit_arena::must_rc(self.target),
                &**crate::graph::unit_arena::must_rc(self.depth),
            ],
        )
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        ItemTokens::literal_as2(&format!(
            "duplicateMovieClip({},{},{})",
            crate::graph::item_arena::with_item(self.target, |item| item
                .tokens(local_data)
                .render_as2())
            .unwrap_or_default(),
            crate::graph::item_arena::with_item(self.source, |item| item
                .tokens(local_data)
                .render_as2())
            .unwrap_or_default(),
            crate::graph::item_arena::with_item(self.depth, |item| item
                .tokens(local_data)
                .render_as2())
            .unwrap_or_default()
        ))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<CloneSpriteActionItem>() {
            Some(other_item) => {
                crate::graph::item_arena::with_item(self.source, |item| {
                    item.item_equals(&crate::graph::unit_arena::must_rc(other_item.source))
                })
                .unwrap_or_default()
                    && crate::graph::item_arena::with_item(self.target, |item| {
                        item.item_equals(&crate::graph::unit_arena::must_rc(other_item.target))
                    })
                    .unwrap_or_default()
                    && crate::graph::item_arena::with_item(self.depth, |item| {
                        item.item_equals(&crate::graph::unit_arena::must_rc(other_item.depth))
                    })
                    .unwrap_or_default()
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<CloneSpriteActionItem>() {
            Some(other_item) => {
                objects_value_equals(
                    &**crate::graph::unit_arena::must_rc(self.source),
                    &**crate::graph::unit_arena::must_rc(other_item.source),
                ) && objects_value_equals(
                    &**crate::graph::unit_arena::must_rc(self.target),
                    &**crate::graph::unit_arena::must_rc(other_item.target),
                ) && objects_value_equals(
                    &**crate::graph::unit_arena::must_rc(self.depth),
                    &**crate::graph::unit_arena::must_rc(other_item.depth),
                )
            }
            None => false,
        }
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
