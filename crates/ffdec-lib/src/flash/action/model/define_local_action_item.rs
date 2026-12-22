// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.DefineLocalActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: highlight data dropped;
//! identifier validity/printing use the documented
//! stand-ins (invalid names print via the identity
//! `print_identifier`, as Java's obfuscated form does
//! without deobfuscation data).

use std::any::Any;

use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{
    ActionItem, ActionItemBase, is_valid_name, print_identifier, strip_quotes_tokens,
};
use super::direct_value_action_item::DirectValueActionItem;
use super::set_type_action_item::SetTypeActionItem;

/// Extra invalid-name exceptions (Java literal list in
/// `DefineLocalActionItem.appendTo`).
const NAME_EXCEPTIONS: &[&str] = &[
    "this",
    "super",
    "true",
    "false",
    "NaN",
    "null",
    "newline",
    "Infinity",
    "undefined",
    "get",
    "set",
    "each",
];

/// Define local (Java `DefineLocalActionItem`).
#[derive(Debug)]
pub struct DefineLocalActionItem {
    action_item: ActionItemBase,
    /// Variable name item (Java `name`).
    pub name: crate::graph::item_arena::ItemId,
    temp_register: i32,
}

impl DefineLocalActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            name: arena.copy_subtree(self.name),
            temp_register: self.temp_register,
        }
    }
}

impl DefineLocalActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            name: self.name,
            temp_register: self.temp_register,
        }
    }
}

impl DefineLocalActionItem {
    /// Constructs the item (Java constructor; `value`
    /// may be absent).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        name: crate::graph::item_arena::ItemId,
        value: Option<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
                value,
            ),
            name,
            temp_register: -1,
        }
    }

    /// Optional assigned value (Java `value` field).
    #[must_use]
    pub fn value(&self) -> Option<crate::graph::item_arena::ItemRc> {
        self.action_item
            .base
            .value
            .and_then(crate::graph::item_arena::item_rc)
    }
}

impl GraphTargetItem for DefineLocalActionItem {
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
        visitor.visit(self.name);
        if let Some(value_id) = self.base().value {
            visitor.visit(value_id);
        }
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
        if let Some(value) = self.value() {
            ret.extend(value.get_needed_sources());
        }
        ret.extend(
            crate::graph::item_arena::with_item(self.name, |item| item.get_needed_sources())
                .unwrap_or_default(),
        );
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let invalid_direct_string = crate::graph::unit_arena::must_rc(self.name)
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .is_some_and(|item| {
                item.is_string()
                    && !is_valid_name(&item.to_string_no_quotes(local_data), NAME_EXCEPTIONS)
            });
        let name_toks: String = if invalid_direct_string {
            let text = crate::graph::unit_arena::must_rc(self.name)
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
                .map_or_default(|item| item.to_string_no_quotes(local_data));
            let printed = print_identifier(&text);
            ItemTokens::literal_as2(&printed).render_as2()
        } else {
            strip_quotes_tokens(&**crate::graph::unit_arena::must_rc(self.name), local_data)
                .render_as2()
        };
        let undefined_direct = self.value().is_some_and(|value| {
            value
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
                .is_some_and(|item| matches!(item.value, PushValue::Undefined))
        });
        if self.value().is_none() || undefined_direct {
            return ItemTokens::literal_as2(&format!("var {name_toks}"));
        }
        let value_toks: String = self
            .value()
            .map_or_else(String::new, |value| value.tokens(local_data).render_as2());
        ItemTokens::literal_as2(&format!("var {name_toks} = {value_toks}"))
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
        match other.as_any().downcast_ref::<DefineLocalActionItem>() {
            Some(other_item) => {
                crate::graph::item_arena::with_item(self.name, |item| {
                    item.item_equals(&crate::graph::unit_arena::must_rc(other_item.name))
                })
                .unwrap_or_default()
                    && match (self.value(), other_item.value()) {
                        (Some(left), Some(right)) => left.item_equals(&right),
                        (None, None) => true,
                        _ => false,
                    }
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<DefineLocalActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.name, other_item.name)
                    && match (
                        self.action_item.base.value,
                        other_item.action_item.base.value,
                    ) {
                        (Some(left), Some(right)) => objects_value_equals(left, right),
                        (None, None) => true,
                        _ => false,
                    }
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

impl ActionItem for DefineLocalActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SetTypeActionItem for DefineLocalActionItem {
    fn get_object(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(DefineLocalActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            self.name,
            None,
        )))
    }

    fn get_value(&self) -> crate::graph::item_arena::ItemId {
        match self.base().value {
            Some(value) => value,
            None => crate::graph::item_arena::alloc_current(Box::new(
                crate::graph::model::any_item::AnyItem::new(),
            )),
        }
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

impl SimpleValue for DefineLocalActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
