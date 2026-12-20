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
    pub constructor: Box<dyn GraphTargetItem>,
    /// Object operand (Java `object`).
    pub object: Box<dyn GraphTargetItem>,
}

impl Clone for CastOpActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            constructor: self.constructor.clone_box(),
            object: self.object.clone_box(),
        }
    }
}

impl CastOpActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        constructor: Box<dyn GraphTargetItem>,
        object: Box<dyn GraphTargetItem>,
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

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.constructor.as_ref());
        visitor.visit(self.object.as_ref());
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
        ret.extend(self.constructor.get_needed_sources());
        ret.extend(self.object.get_needed_sources());
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as2::Tokens::new();
        out.append(strip_quotes_tokens(self.constructor.as_ref(), local_data).into_as2());
        out.append("(");
        out.append(self.object.tokens(local_data).into_as2());
        out.append(")");
        ItemTokens::As2(out)
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<CastOpActionItem>() {
            Some(other_item) => {
                self.constructor
                    .item_equals(other_item.constructor.as_ref())
                    && self.object.item_equals(other_item.object.as_ref())
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<CastOpActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.constructor.as_ref(), other_item.constructor.as_ref())
                    && objects_value_equals(self.object.as_ref(), other_item.object.as_ref())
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
