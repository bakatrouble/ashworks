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

use ash_ast::as2::ast::{BinaryOperator, Expr as As2Expr, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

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
use crate::graph::token_render::{as2_assign_operator, as2_option_expr};
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase, is_valid_name, strip_quotes_tokens};
use super::as2_class_member_scope::As2ClassMemberScope;
use super::direct_value_action_item::DirectValueActionItem;
use super::get_member_action_item::GetMemberActionItem;
use super::set_type_action_item::SetTypeActionItem;
use crate::graph::graph_target_item::helpers::objects_value_equals_rc;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// Set member (Java `SetMemberActionItem`).
#[derive(Debug)]
pub struct SetMemberActionItem {
    action_item: ActionItemBase,
    /// Object expression (Java `object`).
    pub object: ItemId,
    /// Member name item (Java `objectName`).
    pub object_name: ItemId,
    /// Compound-assignment right side (Java
    /// `compoundValue`).
    pub compound_value: Option<ItemId>,
    /// Compound operator text (Java
    /// `compoundOperator`).
    pub compound_operator: Option<BinaryOperator>,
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
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            object: arena.copy_subtree(self.object),
            object_name: arena.copy_subtree(self.object_name),
            compound_value: self.compound_value.map(|id| arena.copy_subtree(id)),
            compound_operator: self.compound_operator,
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
            compound_operator: self.compound_operator,
            is_setter: self.is_setter,
            temp_register: self.temp_register,
        }
    }
}

impl SetMemberActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        object: ItemId,
        object_name: ItemId,
        value: ItemId,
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
    pub fn value(&self) -> ItemRc {
        must_rc(self.action_item.base.value_required())
    }
}

impl GraphTargetItem for SetMemberActionItem {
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
        ret.extend(with_item(self.object, |item| item.get_needed_sources()).unwrap_or_default());
        ret.extend(
            with_item(self.object_name, |item| item.get_needed_sources()).unwrap_or_default(),
        );
        ret.extend(self.value().get_needed_sources());
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let target: As2Expr =
            if As2ClassMemberScope::can_shorten(self.object, self.object_name, local_data) {
                strip_quotes_tokens(&**must_rc(self.object_name), local_data).expr_as2()
            } else {
                let long_object = must_rc(self.object)
                    .as_any()
                    .downcast_ref::<DirectValueActionItem>()
                    .is_some_and(|item| matches!(item.value, PushValue::Int(_)));
                let mut object = with_item(self.object, |item| item.tokens(local_data))
                    .map_or_else(
                        || {
                            As2Spanned::new(
                                As2Span::default(),
                                As2ExprKind::Placeholder(String::new()),
                            )
                        },
                        ItemTokens::expr_as2,
                    );
                if long_object {
                    object = As2Spanned::new(
                        As2Span::default(),
                        As2ExprKind::Parenthesis(Box::new(object)),
                    );
                }
                let bracket = match must_rc(self.object_name)
                    .as_any()
                    .downcast_ref::<DirectValueActionItem>()
                {
                    None => true,
                    Some(item) => {
                        !item.is_string()
                            || !is_valid_name(&item.to_string_no_quotes(local_data), &[])
                    }
                };
                let name = if bracket {
                    with_item(self.object_name, |item| item.tokens(local_data)).map_or_else(
                        || {
                            As2Spanned::new(
                                As2Span::default(),
                                As2ExprKind::Placeholder(String::new()),
                            )
                        },
                        ItemTokens::expr_as2,
                    )
                } else {
                    As2Expr::string(
                        strip_quotes_tokens(&**must_rc(self.object_name), local_data).render_as2(),
                    )
                };
                As2Spanned::new(
                    As2Span::default(),
                    As2ExprKind::Field(Box::new(object), Box::new(name)),
                )
            };
        if let Some(operator) = self.compound_operator {
            let value = self
                .compound_value
                .and_then(|value_id| with_item(value_id, |compound| compound.tokens(local_data)));
            if let Some(op) = as2_assign_operator(operator) {
                let value_expr = as2_option_expr(value);
                return ItemTokens::as2_expr(As2Spanned::new(
                    As2Span::default(),
                    As2ExprKind::BinaryOperator(op, Box::new(target), Box::new(value_expr)),
                ));
            }
            let value_toks = value.as_ref().map_or_default(ItemTokens::render_as2);
            return ItemTokens::as2_expr(As2Spanned::new(
                As2Span::default(),
                As2ExprKind::Placeholder(format!(
                    "{} {}= {value_toks}",
                    ItemTokens::as2_expr(target.clone()).render_as2(),
                    operator.text()
                )),
            ));
        }
        let value_expr = self.value().tokens(local_data).expr_as2();
        ItemTokens::as2_expr(As2Spanned::new(
            As2Span::default(),
            As2ExprKind::BinaryOperator(
                BinaryOperator::Assign,
                Box::new(target),
                Box::new(value_expr),
            ),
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
        match other.as_any().downcast_ref::<SetMemberActionItem>() {
            Some(other_item) => {
                with_item(self.object, |item| {
                    item.item_equals(&must_rc(other_item.object))
                })
                .unwrap_or_default()
                    && with_item(self.object_name, |item| {
                        item.item_equals(&must_rc(other_item.object_name))
                    })
                    .unwrap_or_default()
                    && self.value().item_equals(&other_item.value())
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &ItemRc) -> bool {
        match other.as_any().downcast_ref::<SetMemberActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.object, other_item.object)
                    && objects_value_equals(self.object_name, other_item.object_name)
                    && objects_value_equals_rc(&self.value(), &other_item.value())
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

impl ActionItem for SetMemberActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SetTypeActionItem for SetMemberActionItem {
    fn get_object(&self) -> ItemId {
        alloc_current(Box::new(GetMemberActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            self.object,
            self.object_name,
        )))
    }

    fn get_value(&self) -> ItemId {
        self.action_item.base.value_required()
    }

    fn set_temp_register(&mut self, reg_index: i32) {
        self.temp_register = reg_index;
    }

    fn get_temp_register(&self) -> i32 {
        self.temp_register
    }

    fn set_value(&mut self, value: ItemId) {
        self.action_item.base.value = Some(value);
    }

    fn get_compound_value(&self) -> Option<ItemRc> {
        self.compound_value.map(must_rc)
    }

    fn set_compound_value(&mut self, value: Option<ItemId>) {
        self.compound_value = value;
    }

    fn set_compound_operator(&mut self, operator: Option<BinaryOperator>) {
        self.compound_operator = operator;
    }

    fn get_compound_operator(&self) -> Option<BinaryOperator> {
        self.compound_operator
    }
}

impl SimpleValue for SetMemberActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
