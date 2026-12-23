// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.StoreRegisterActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: highlight data dropped;
//! identifier printing uses the identity stand-in
//! (see `action_item`); the Java `isCompileTime`
//! override is commented out upstream, so the trait
//! default (false) applies.

use std::any::Any;

use ash_ast::as2::ast::{
    BinaryOperator, Declaration as As2Declaration, Expr as As2Expr, ExprKind as As2ExprKind,
};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::flash::EcmaValue;
use crate::flash::action::swf4::push::{PushValue, RegisterNumber};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_ASSIGNMENT, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::token_render::{as2_assign_operator, as2_option_expr};
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase, print_identifier};
use super::direct_value_action_item::DirectValueActionItem;
use super::set_type_action_item::SetTypeActionItem;
use crate::graph::graph_target_item::helpers::objects_value_equals_rc;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// Store register (Java `StoreRegisterActionItem`).
#[derive(Debug)]
pub struct StoreRegisterActionItem {
    action_item: ActionItemBase,
    /// Register being stored to (Java `register`).
    pub register: RegisterNumber,
    /// Declaration form (`var Name = ...`) (Java
    /// `define`).
    pub define: bool,
    /// Temporary (no assignment printed) (Java
    /// `temporary`).
    pub temporary: bool,
    /// Compound-assignment right side (Java
    /// `compoundValue`).
    pub compound_value: Option<ItemId>,
    /// Compound operator text (Java
    /// `compoundOperator`).
    pub compound_operator: Option<BinaryOperator>,
    temp_register: i32,
}

impl StoreRegisterActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            register: self.register.clone(),
            define: self.define,
            temporary: self.temporary,
            compound_value: self.compound_value.map(|id| arena.copy_subtree(id)),
            compound_operator: self.compound_operator,
            temp_register: self.temp_register,
        }
    }
}

impl StoreRegisterActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            register: self.register.clone(),
            define: self.define,
            temporary: self.temporary,
            compound_value: self.compound_value,
            compound_operator: self.compound_operator,
            temp_register: self.temp_register,
        }
    }
}

impl StoreRegisterActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        register: RegisterNumber,
        value: ItemId,
        define: bool,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_ASSIGNMENT,
                Some(value),
            ),
            register,
            define,
            temporary: false,
            compound_value: None,
            compound_operator: None,
            temp_register: -1,
        }
    }

    /// The stored value (Java `value` field; always set
    /// by the constructor).
    #[must_use]
    pub fn value(&self) -> ItemRc {
        must_rc(self.action_item.base.value_required())
    }
}

impl GraphTargetItem for StoreRegisterActionItem {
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
        if let Some(value_id) = self.base().value {
            visitor.visit(value_id);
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
        // Java: super + value sources (the default
        // already includes the wrapped value).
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
        ret.extend(self.value().get_needed_sources());
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        if self.temporary {
            return self.value().tokens(local_data);
        }
        let printed = print_identifier(&self.register.translate());
        let target: As2Expr = if self.define {
            As2Spanned::new(
                As2Span::default(),
                As2ExprKind::Declare(Box::new(As2Spanned::new(
                    As2Span::default(),
                    As2Declaration {
                        name: As2Spanned::new(As2Span::default(), printed),
                        value: None,
                        type_name: None,
                    },
                ))),
            )
        } else {
            ItemTokens::as2_parsed(&printed)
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
        let value_is_undefined_direct = self
            .value()
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .is_some_and(|item| matches!(item.value, PushValue::Undefined));
        if value_is_undefined_direct {
            return ItemTokens::as2_expr(target);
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

    fn get_result(&self) -> Option<EcmaValue> {
        self.value().get_result()
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        match other.as_any().downcast_ref::<StoreRegisterActionItem>() {
            Some(other_item) => {
                self.register == other_item.register
                    && self.value().item_equals(&other_item.value())
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &ItemRc) -> bool {
        match other.as_any().downcast_ref::<StoreRegisterActionItem>() {
            Some(other_item) => {
                self.register == other_item.register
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

impl ActionItem for StoreRegisterActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SetTypeActionItem for StoreRegisterActionItem {
    fn get_object(&self) -> ItemId {
        self.get_object_item()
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

impl StoreRegisterActionItem {
    /// Object form (Java `getObject`: a direct-value
    /// item over the register; Java passes a null
    /// constant pool, ported as empty).
    #[must_use]
    pub fn get_object_item(&self) -> ItemId {
        alloc_current(Box::new(DirectValueActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            -1,
            PushValue::Register(self.register.clone()),
            std::rc::Rc::default(),
        )))
    }
}

impl SimpleValue for StoreRegisterActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
