// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.SetPropertyActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110); an
//! out-of-range property index renders empty where
//! Java would throw.

use std::any::Any;

use crate::flash::action::action::PROPERTY_NAMES;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_ASSIGNMENT, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase, is_empty_string};
use super::get_property_action_item::GetPropertyActionItem;
use super::set_type_action_item::SetTypeActionItem;

fn property_name(property_index: i32) -> &'static str {
    usize::try_from(property_index)
        .ok()
        .and_then(|index| PROPERTY_NAMES.get(index))
        .copied()
        .unwrap_or_default()
}

/// Set property (Java `SetPropertyActionItem`).
#[derive(Debug)]
pub struct SetPropertyActionItem {
    action_item: ActionItemBase,
    /// Target item (Java `target`).
    pub target: crate::graph::item_arena::ItemId,
    /// Property index into `PROPERTY_NAMES` (Java
    /// `propertyIndex`).
    pub property_index: i32,
    temp_register: i32,
}

impl SetPropertyActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            target: arena.copy_subtree(self.target),
            property_index: self.property_index,
            temp_register: self.temp_register,
        }
    }
}

impl SetPropertyActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            target: self.target,
            property_index: self.property_index,
            temp_register: self.temp_register,
        }
    }
}

impl SetPropertyActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        target: crate::graph::item_arena::ItemId,
        property_index: i32,
        value: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_ASSIGNMENT,
                Some(value),
            ),
            target,
            property_index,
            temp_register: -1,
        }
    }

    /// The assigned value (Java `value` field; always
    /// set by the constructor).
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "constructor always sets the wrapped value, as Java's super(value)"
    )]
    pub fn value(&self) -> crate::graph::item_arena::ItemRc {
        crate::graph::unit_arena::must_rc(
            self.action_item
                .base
                .value
                .expect("value set by constructor"),
        )
    }
}

impl GraphTargetItem for SetPropertyActionItem {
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
        if let Some(value) = self.action_item.base.value {
            visitor.visit(value);
        }
    }

    fn get_first_part(&self) -> Option<GraphPartRef> {
        // Java: value.getFirstPart().
        self.value().get_first_part()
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
        ret.extend(self.value().get_needed_sources());
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let name = property_name(self.property_index);
        if is_empty_string(&**crate::graph::unit_arena::must_rc(self.target)) {
            let value_toks = self.value().tokens(local_data).render_as2();
            return ItemTokens::literal_as2(&format!("{name} = {value_toks}"));
        }
        ItemTokens::literal_as2(&format!(
            "setProperty({}, {name}, {})",
            crate::graph::item_arena::with_item(self.target, |item| item
                .tokens(local_data)
                .render_as2())
            .unwrap_or_default(),
            self.value().tokens(local_data).render_as2()
        ))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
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
        match other.as_any().downcast_ref::<SetPropertyActionItem>() {
            Some(other_item) => {
                self.property_index == other_item.property_index
                    && crate::graph::item_arena::with_item(self.target, |item| {
                        item.item_equals(&crate::graph::unit_arena::must_rc(other_item.target))
                    })
                    .unwrap_or_default()
                    && self.value().item_equals(&other_item.value())
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<SetPropertyActionItem>() {
            Some(other_item) => {
                self.property_index == other_item.property_index
                    && objects_value_equals(self.target, other_item.target)
                    && crate::graph::graph_target_item::helpers::objects_value_equals_rc(
                        &self.value(),
                        &other_item.value(),
                    )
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

impl ActionItem for SetPropertyActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SetTypeActionItem for SetPropertyActionItem {
    fn get_object(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(GetPropertyActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            self.target,
            self.property_index,
        )))
    }

    #[expect(
        clippy::expect_used,
        reason = "constructor always sets the wrapped value, as Java's super(value)"
    )]
    fn get_value(&self) -> crate::graph::item_arena::ItemId {
        self.action_item
            .base
            .value
            .expect("value set by constructor")
    }

    fn set_temp_register(&mut self, reg_index: i32) {
        self.temp_register = reg_index;
    }

    fn get_temp_register(&self) -> i32 {
        self.temp_register
    }

    fn set_value(&mut self, value: crate::graph::item_arena::ItemId) {
        self.action_item.base.value = Some(value);
    }

    // Java throws UnsupportedOperationException here.
    fn get_compound_value(&self) -> Option<crate::graph::item_arena::ItemRc> {
        panic!("Not supported.");
    }

    fn set_compound_value(&mut self, _value: Option<crate::graph::item_arena::ItemId>) {
        panic!("Not supported.");
    }

    fn set_compound_operator(&mut self, _operator: Option<String>) {
        panic!("Not supported.");
    }

    fn get_compound_operator(&self) -> Option<&str> {
        panic!("Not supported.");
    }
}

impl SimpleValue for SetPropertyActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
