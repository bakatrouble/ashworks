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

use crate::flash::action::action::PROPERTY_NAMES;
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
    pub target: crate::graph::item_arena::ItemId,
    /// Property index into `PROPERTY_NAMES` (Java
    /// `propertyIndex`).
    pub property_index: i32,
    /// Kept for parity; unused by `appendTo` upstream
    /// (Java `useGetPropertyFunction`).
    pub use_get_property_function: bool,
}

impl GetPropertyActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            target: arena.copy_subtree(self.target),
            property_index: self.property_index,
            use_get_property_function: self.use_get_property_function,
        }
    }
}

impl GetPropertyActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            target: self.target,
            property_index: self.property_index,
            use_get_property_function: self.use_get_property_function,
        }
    }
}

impl GetPropertyActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        target: crate::graph::item_arena::ItemId,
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
        visitor.visit(self.target);
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret: Vec<GraphSourceItemPos> = Vec::new();
        if let Some(src) = &self.base().src {
            ret.push(GraphSourceItemPos::new(*src, self.get_pos()));
        }
        ret.extend(
            self.base()
                .more_src
                .iter()
                .map(|pos| GraphSourceItemPos::new(pos.item, pos.pos)),
        );
        ret.extend(
            crate::graph::item_arena::with_item(self.target, |item| item.get_needed_sources())
                .unwrap_or_default(),
        );
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let name = property_name(self.property_index);
        if is_empty_string(&**crate::graph::unit_arena::must_rc(self.target)) {
            return ItemTokens::literal_as2(name);
        }
        ItemTokens::literal_as2(&format!(
            "getProperty({}, {name})",
            crate::graph::item_arena::with_item(self.target, |item| item
                .tokens(local_data)
                .render_as2())
            .unwrap_or_default()
        ))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<GetPropertyActionItem>() {
            Some(other_item) => {
                self.property_index == other_item.property_index
                    && crate::graph::item_arena::with_item(self.target, |item| {
                        item.item_equals(&crate::graph::unit_arena::must_rc(other_item.target))
                    })
                    .unwrap_or_default()
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<GetPropertyActionItem>() {
            Some(other_item) => {
                self.property_index == other_item.property_index
                    && objects_value_equals(self.target, other_item.target)
            }
            None => false,
        }
    }

    fn arena_deep_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        arena.alloc(Box::new(self.arena_copy()))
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
