// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.SetMemberActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: wrap hooks on the writer are
//! dropped; identifier validation uses the documented
//! stand-in in `action_item`; Java `value instanceof
//! Long` maps to `PushValue::Int` (the port's integer
//! variant).

use std::any::Any;

use crate::flash::action::swf4::push::PushValue;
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

use super::action_item::{ActionItem, ActionItemBase, is_valid_name, strip_quotes_tokens};
use super::as2_class_member_scope::As2ClassMemberScope;
use super::direct_value_action_item::DirectValueActionItem;
use super::get_member_action_item::GetMemberActionItem;
use super::set_type_action_item::SetTypeActionItem;

/// Set member (Java `SetMemberActionItem`).
#[derive(Debug)]
pub struct SetMemberActionItem {
    action_item: ActionItemBase,
    /// Object expression (Java `object`).
    pub object: crate::graph::item_arena::ItemId,
    /// Member name item (Java `objectName`).
    pub object_name: crate::graph::item_arena::ItemId,
    /// Compound-assignment right side (Java
    /// `compoundValue`).
    pub compound_value: Option<crate::graph::item_arena::ItemId>,
    /// Compound operator text (Java
    /// `compoundOperator`).
    pub compound_operator: Option<String>,
    /// Setter-call form (`__set__` in `toSource`) (Java
    /// `isSetter`).
    pub is_setter: bool,
    temp_register: i32,
}

impl SetMemberActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            object: arena.copy_subtree(self.object),
            object_name: arena.copy_subtree(self.object_name),
            compound_value: self.compound_value.map(|id| arena.copy_subtree(id)),
            compound_operator: self.compound_operator.clone(),
            is_setter: self.is_setter,
            temp_register: self.temp_register,
        }
    }
}

impl SetMemberActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            object: self.object,
            object_name: self.object_name,
            compound_value: self.compound_value,
            compound_operator: self.compound_operator.clone(),
            is_setter: self.is_setter,
            temp_register: self.temp_register,
        }
    }
}

impl SetMemberActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        object: crate::graph::item_arena::ItemId,
        object_name: crate::graph::item_arena::ItemId,
        value: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_ASSIGNMENT,
                Some(value),
            ),
            object,
            object_name,
            compound_value: None,
            compound_operator: None,
            is_setter: false,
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

impl GraphTargetItem for SetMemberActionItem {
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
        visitor.visit(self.object);
        visitor.visit(self.object_name);
        if let Some(value) = self.action_item.base.value {
            visitor.visit(value);
        }
        if let Some(compound) = self.compound_value {
            visitor.visit(compound);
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
            crate::graph::item_arena::with_item(self.object, |item| item.get_needed_sources())
                .unwrap_or_default(),
        );
        ret.extend(
            crate::graph::item_arena::with_item(self.object_name, |item| item.get_needed_sources())
                .unwrap_or_default(),
        );
        ret.extend(self.value().get_needed_sources());
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let head: String =
            if As2ClassMemberScope::can_shorten(self.object, self.object_name, local_data) {
                strip_quotes_tokens(
                    &**crate::graph::unit_arena::must_rc(self.object_name),
                    local_data,
                )
                .render_as2()
            } else {
                let long_object = crate::graph::unit_arena::must_rc(self.object)
                    .as_any()
                    .downcast_ref::<DirectValueActionItem>()
                    .is_some_and(|item| matches!(item.value, PushValue::Int(_)));
                let object_toks = crate::graph::item_arena::with_item(self.object, |item| {
                    item.tokens(local_data).render_as2()
                })
                .unwrap_or_default();
                let object_toks: String = if long_object {
                    format!("({object_toks})")
                } else {
                    object_toks
                };
                let bracket = match crate::graph::unit_arena::must_rc(self.object_name)
                    .as_any()
                    .downcast_ref::<DirectValueActionItem>()
                {
                    None => true,
                    Some(item) => {
                        !item.is_string()
                            || !is_valid_name(&item.to_string_no_quotes(local_data), &[])
                    }
                };
                if bracket {
                    let name_toks = crate::graph::item_arena::with_item(self.object_name, |item| {
                        item.tokens(local_data).render_as2()
                    })
                    .unwrap_or_default();
                    format!("{object_toks}[{name_toks}]")
                } else {
                    let name_toks = strip_quotes_tokens(
                        &**crate::graph::unit_arena::must_rc(self.object_name),
                        local_data,
                    )
                    .render_as2();
                    format!("{object_toks}.{name_toks}")
                }
            };
        let tail: String = if let Some(operator) = &self.compound_operator {
            let value_toks: String = self.compound_value.map_or_default(|__value_id| {
                crate::graph::item_arena::with_item(__value_id, |compound| {
                    compound.tokens(local_data).render_as2()
                })
                .unwrap_or_default()
            });
            format!(" {operator}= {value_toks}")
        } else {
            format!(" = {}", self.value().tokens(local_data).render_as2())
        };
        ItemTokens::literal_as2(&format!("{head}{tail}"))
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
        match other.as_any().downcast_ref::<SetMemberActionItem>() {
            Some(other_item) => {
                crate::graph::item_arena::with_item(self.object, |item| {
                    item.item_equals(&crate::graph::unit_arena::must_rc(other_item.object))
                })
                .unwrap_or_default()
                    && crate::graph::item_arena::with_item(self.object_name, |item| {
                        item.item_equals(&crate::graph::unit_arena::must_rc(other_item.object_name))
                    })
                    .unwrap_or_default()
                    && self.value().item_equals(&other_item.value())
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<SetMemberActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.object, other_item.object)
                    && objects_value_equals(self.object_name, other_item.object_name)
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

impl ActionItem for SetMemberActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SetTypeActionItem for SetMemberActionItem {
    fn get_object(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(GetMemberActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            self.object,
            self.object_name,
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

    fn get_compound_value(&self) -> Option<crate::graph::item_arena::ItemRc> {
        self.compound_value.map(crate::graph::unit_arena::must_rc)
    }

    fn set_compound_value(&mut self, value: Option<crate::graph::item_arena::ItemId>) {
        self.compound_value = value;
    }

    fn set_compound_operator(&mut self, operator: Option<String>) {
        self.compound_operator = operator;
    }

    fn get_compound_operator(&self) -> Option<&str> {
        self.compound_operator.as_deref()
    }
}

impl SimpleValue for SetMemberActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
