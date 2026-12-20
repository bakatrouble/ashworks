// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.GetPropertyActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110; the
//! `useGetPropertyFunction` field is stored but, as in
//! Java, unused by `appendTo`); an out-of-range
//! property index renders empty where Java would throw
//! `ArrayIndexOutOfBoundsException`.

use std::any::Any;
use std::rc::Rc;

use crate::flash::action::action::PROPERTY_NAMES;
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

use super::action_item::{ActionItem, ActionItemBase, is_empty_string};

fn property_name(property_index: i32) -> &'static str {
    usize::try_from(property_index)
        .ok()
        .and_then(|index| PROPERTY_NAMES.get(index))
        .copied()
        .unwrap_or_default()
}

/// Get property (Java `GetPropertyActionItem`).
#[derive(Debug)]
pub struct GetPropertyActionItem {
    action_item: ActionItemBase,
    /// Target item (Java `target`).
    pub target: Box<dyn GraphTargetItem>,
    /// Property index into `PROPERTY_NAMES` (Java
    /// `propertyIndex`).
    pub property_index: i32,
    /// Kept for parity; unused by `appendTo` upstream
    /// (Java `useGetPropertyFunction`).
    pub use_get_property_function: bool,
}

impl Clone for GetPropertyActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            target: self.target.clone_box(),
            property_index: self.property_index,
            use_get_property_function: self.use_get_property_function,
        }
    }
}

impl GetPropertyActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        target: Box<dyn GraphTargetItem>,
        property_index: i32,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            target,
            property_index,
            use_get_property_function: true,
        }
    }
}

impl GraphTargetItem for GetPropertyActionItem {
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
        visitor.visit(self.target.as_ref());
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
        ret.extend(self.target.get_needed_sources());
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as2::Tokens::new();
        let name = property_name(self.property_index);
        if is_empty_string(self.target.as_ref()) {
            out.append(name);
            return ItemTokens::As2(out);
        }
        out.append("getProperty");
        out.append("(");
        out.append(self.target.tokens(local_data).into_as2());
        out.append(", ");
        out.append(name);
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
        match other.as_any().downcast_ref::<GetPropertyActionItem>() {
            Some(other_item) => {
                self.property_index == other_item.property_index
                    && self.target.item_equals(other_item.target.as_ref())
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<GetPropertyActionItem>() {
            Some(other_item) => {
                self.property_index == other_item.property_index
                    && objects_value_equals(self.target.as_ref(), other_item.target.as_ref())
            }
            None => false,
        }
    }
}

impl ActionItem for GetPropertyActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for GetPropertyActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
