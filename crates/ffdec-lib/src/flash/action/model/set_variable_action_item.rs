// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.SetVariableActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: highlight data dropped;
//! identifier printing/validation use the documented
//! stand-ins in `action_item`; the compile-time
//! dependency-set cycle guard is dropped (port box
//! trees cannot cycle).

use std::any::Any;

use ash_ast::as2::ast::{BinaryOperator, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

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

use super::action_item::{ActionItem, ActionItemBase, is_valid_name, print_identifier};
use super::direct_value_action_item::DirectValueActionItem;
use super::get_variable_action_item::GetVariableActionItem;
use super::set_type_action_item::SetTypeActionItem;
use super::store_register_action_item::StoreRegisterActionItem;
use crate::graph::graph_target_item::helpers::objects_value_equals_rc;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// Set variable (Java `SetVariableActionItem`).
#[derive(Debug)]
pub struct SetVariableActionItem {
    action_item: ActionItemBase,
    /// Variable name item (Java `name`).
    pub name: ItemId,
    /// Compound-assignment right side (Java
    /// `compoundValue`).
    pub compound_value: Option<ItemId>,
    /// Compound operator text (Java
    /// `compoundOperator`).
    pub compound_operator: Option<BinaryOperator>,
    /// Force the `set()` form in source output (Java
    /// `forceUseSet`).
    pub force_use_set: bool,
    temp_register: i32,
}

impl SetVariableActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            name: arena.copy_subtree(self.name),
            compound_value: self.compound_value.map(|id| arena.copy_subtree(id)),
            compound_operator: self.compound_operator,
            force_use_set: self.force_use_set,
            temp_register: self.temp_register,
        }
    }
}

impl SetVariableActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            name: self.name,
            compound_value: self.compound_value,
            compound_operator: self.compound_operator,
            force_use_set: self.force_use_set,
            temp_register: self.temp_register,
        }
    }
}

impl SetVariableActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        name: ItemId,
        value: ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_ASSIGNMENT,
                Some(value),
            ),
            name,
            compound_value: None,
            compound_operator: None,
            force_use_set: false,
            temp_register: -1,
        }
    }

    /// The assigned value (Java `value` field; always
    /// set by the constructor unless replaced via
    /// `set_value` with `None`-carrying trait calls —
    /// the base slot is `Option` in the port).
    #[must_use]
    pub fn value(&self) -> ItemRc {
        must_rc(self.action_item.base.value_required())
    }

    fn result_needed(&self) -> bool {
        self.value()
            .as_any()
            .downcast_ref::<StoreRegisterActionItem>()
            .is_some_and(|item| item.temporary)
    }

    fn is_valid_name(&self, local_data: &LocalData) -> bool {
        match must_rc(self.name)
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
        {
            Some(item) => {
                item.is_string()
                    && is_valid_name(&item.to_string_no_quotes(local_data), &["this", "super"])
            }
            None => false,
        }
    }
}

impl GraphTargetItem for SetVariableActionItem {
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
        visitor.visit(self.name);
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
        ret.extend(with_item(self.name, |item| item.get_needed_sources()).unwrap_or_default());
        ret.extend(self.value().get_needed_sources());
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        if self.is_valid_name(local_data) || self.result_needed() {
            let name_text = must_rc(self.name)
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
                .map_or_default(|item| item.to_string_no_quotes(local_data));
            let target = ItemTokens::as2_parsed(&print_identifier(&name_text));
            if let Some(operator) = self.compound_operator {
                let value = self.compound_value.and_then(|value_id| {
                    with_item(value_id, |compound| compound.tokens(local_data))
                });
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
            return ItemTokens::as2_expr(As2Spanned::new(
                As2Span::default(),
                As2ExprKind::BinaryOperator(
                    BinaryOperator::Assign,
                    Box::new(target),
                    Box::new(value_expr),
                ),
            ));
        }
        let name_expr = as2_option_expr(with_item(self.name, |item| item.tokens(local_data)));
        let value_expr = self.value().tokens(local_data).expr_as2();
        ItemTokens::as2_expr(As2Spanned::new(
            As2Span::default(),
            As2ExprKind::SetVariable(Box::new(name_expr), Box::new(value_expr)),
        ))
    }

    fn is_compile_time(&self) -> bool {
        self.value().is_compile_time()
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
        match other.as_any().downcast_ref::<SetVariableActionItem>() {
            Some(other_item) => {
                with_item(self.name, |item| {
                    item.item_equals(&must_rc(other_item.name))
                })
                .unwrap_or_default()
                    && self.value().item_equals(&other_item.value())
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &ItemRc) -> bool {
        match other.as_any().downcast_ref::<SetVariableActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.name, other_item.name)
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

impl ActionItem for SetVariableActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SetTypeActionItem for SetVariableActionItem {
    fn get_object(&self) -> ItemId {
        alloc_current(Box::new(GetVariableActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            self.name,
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

impl SimpleValue for SetVariableActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
