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

use ash_ast::as2::ast::{BinaryOperator, Expr as As2Expr, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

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
use crate::graph::graph_target_item::helpers::objects_value_equals_rc;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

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
    pub target: ItemId,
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
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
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
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        target: ItemId,
        property_index: i32,
        value: ItemId,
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
    pub fn value(&self) -> ItemRc {
        must_rc(self.action_item.base.value_required())
    }
}

impl GraphTargetItem for SetPropertyActionItem {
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
        ret.extend(with_item(self.target, |item| item.get_needed_sources()).unwrap_or_default());
        ret.extend(self.value().get_needed_sources());
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let name = property_name(self.property_index);
        if is_empty_string(&**must_rc(self.target)) {
            let value_expr = self.value().tokens(local_data).expr_as2();
            return ItemTokens::as2_expr(As2Spanned::new(
                As2Span::default(),
                As2ExprKind::BinaryOperator(
                    BinaryOperator::Assign,
                    Box::new(As2Expr::ident(name)),
                    Box::new(value_expr),
                ),
            ));
        }
        let target_expr = with_item(self.target, |item| item.tokens(local_data))
            .map_or_else(|| As2Expr::placeholder(String::new()), ItemTokens::expr_as2);
        let value_expr = self.value().tokens(local_data).expr_as2();
        ItemTokens::as2_expr(As2Spanned::new(
            As2Span::default(),
            As2ExprKind::Call {
                name: Box::new(As2Expr::ident("setProperty")),
                args: vec![target_expr, As2Expr::ident(name), value_expr],
            },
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
        match other.as_any().downcast_ref::<SetPropertyActionItem>() {
            Some(other_item) => {
                self.property_index == other_item.property_index
                    && with_item(self.target, |item| {
                        item.item_equals(&must_rc(other_item.target))
                    })
                    .unwrap_or_default()
                    && self.value().item_equals(&other_item.value())
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &ItemRc) -> bool {
        match other.as_any().downcast_ref::<SetPropertyActionItem>() {
            Some(other_item) => {
                self.property_index == other_item.property_index
                    && objects_value_equals(self.target, other_item.target)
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

impl ActionItem for SetPropertyActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SetTypeActionItem for SetPropertyActionItem {
    fn get_object(&self) -> ItemId {
        alloc_current(Box::new(GetPropertyActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            self.target,
            self.property_index,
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

    // Java throws UnsupportedOperationException here.
    fn get_compound_value(&self) -> Option<ItemRc> {
        panic!("Not supported.");
    }

    fn set_compound_value(&mut self, _value: Option<ItemId>) {
        panic!("Not supported.");
    }

    fn set_compound_operator(&mut self, _operator: Option<BinaryOperator>) {
        panic!("Not supported.");
    }

    fn get_compound_operator(&self) -> Option<BinaryOperator> {
        panic!("Not supported.");
    }
}

impl SimpleValue for SetPropertyActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
