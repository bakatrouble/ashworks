// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.CastOpActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).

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

use super::action_item::{ActionItem, ActionItemBase, strip_quotes_tokens};

/// Cast operator (Java `CastOpActionItem`).
#[derive(Debug)]
pub struct CastOpActionItem {
    action_item: ActionItemBase,
    /// Constructor operand (Java `constructor`).
    pub constructor: crate::graph::item_arena::ItemId,
    /// Object operand (Java `object`).
    pub object: crate::graph::item_arena::ItemId,
}

impl Clone for CastOpActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            constructor: self.constructor,
            object: self.object,
        }
    }
}

impl CastOpActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        constructor: crate::graph::item_arena::ItemId,
        object: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            constructor,
            object,
        }
    }
}

impl GraphTargetItem for CastOpActionItem {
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
        visitor.visit(self.constructor);
        visitor.visit(self.object);
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret: Vec<GraphSourceItemPos> = Vec::new();
        if let Some(src) = &self.base().src {
            ret.push(GraphSourceItemPos::new(src.clone(), self.get_pos()));
        }
        ret.extend(
            self.base()
                .more_src
                .iter()
                .map(|pos| GraphSourceItemPos::new(pos.item.clone(), pos.pos)),
        );
        ret.extend(
            crate::graph::item_arena::with_item(self.constructor, |item| item.get_needed_sources())
                .unwrap_or_default(),
        );
        ret.extend(
            crate::graph::item_arena::with_item(self.object, |item| item.get_needed_sources())
                .unwrap_or_default(),
        );
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let constructor_toks = strip_quotes_tokens(
            &**crate::graph::unit_arena::must_rc(self.constructor),
            local_data,
        )
        .render_as2();
        ItemTokens::literal_as2(&format!(
            "{constructor_toks}({})",
            crate::graph::item_arena::with_item(self.object, |item| item
                .tokens(local_data)
                .render_as2())
            .unwrap_or_default()
        ))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<CastOpActionItem>() {
            Some(other_item) => {
                crate::graph::item_arena::with_item(self.constructor, |item| {
                    item.item_equals(&crate::graph::unit_arena::must_rc(other_item.constructor))
                })
                .unwrap_or_default()
                    && crate::graph::item_arena::with_item(self.object, |item| {
                        item.item_equals(&crate::graph::unit_arena::must_rc(other_item.object))
                    })
                    .unwrap_or_default()
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<CastOpActionItem>() {
            Some(other_item) => {
                objects_value_equals(
                    &**crate::graph::unit_arena::must_rc(self.constructor),
                    &**crate::graph::unit_arena::must_rc(other_item.constructor),
                ) && objects_value_equals(
                    &**crate::graph::unit_arena::must_rc(self.object),
                    &**crate::graph::unit_arena::must_rc(other_item.object),
                )
            }
            None => false,
        }
    }
}

impl ActionItem for CastOpActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for CastOpActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
