// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.SetSlotAVM2Item`
//! (Implements the ported `SetTypeAVM2Item` /
//! `AssignmentAVM2Item` clause traits, delegating to the
//! inherent accessors; `toSource` deferred with
//! `AVM2SourceGenerator`; `handleSetCoerce` insertion
//! deferred with the coerce items, so the assigned value
//! prints directly. `getFirstPart` needs no override: the
//! port trait default already delegates to the base value.
//! The src-data name-equality early-out compares rendered
//! strings, as Java does via `getSrcData().localName`.)
//!
//! Mapping: Java `slotName` holds an FFDec `Multiname`
//! object; the port stores its pool index
//! (`slot_name_index`, `None` for Java null).

mod copy_impl;

use ash_ast::as2::ast::BinaryOperator;
use ash_ast::as3::ast::{AssignOp, Expr as As3Expr, ExprKind as As3ExprKind};
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::abc::avm2::instructions::set_type_ins::handle_set_coerce;
use crate::graph::graph_target_item::{PRECEDENCE_ASSIGNMENT, TargetBase, objects_value_equals};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::token_render::{as3_assign_op, as3_option_expr};
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};
use super::clauses::assignment_avm2_item::AssignmentAvm2Item;
use super::clauses::declaration_avm2_item::DeclarationAvm2Item;
use super::get_slot_avm2_item::GetSlotAvm2Item;
use super::set_type_avm2_item::SetTypeAvm2Item;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::clone_id;
use crate::graph::item_arena::item_rc;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// Set-slot item (Java `SetSlotAVM2Item`).
#[derive(Debug)]
pub struct SetSlotAvm2Item {
    avm2: Avm2ItemBase,
    /// Slot multiname pool index (Java `slotName`;
    /// `None` for Java null).
    pub slot_name_index: Option<i32>,
    /// Scope (Java `scope`).
    pub scope: ItemId,
    /// Declaration (Java `declaration`).
    pub declaration: Option<Box<DeclarationAvm2Item>>,
    /// Slot object (Java `slotObject`).
    pub slot_object: ItemId,
    /// Slot index (Java `slotIndex`).
    pub slot_index: i32,
    /// Compound-assignment value (Java `compoundValue`).
    pub compound_value: Option<ItemId>,
    /// Compound-assignment operator (Java
    /// `compoundOperator`).
    pub compound_operator: Option<BinaryOperator>,
    /// Declared type (Java `type`).
    pub type_item: Option<ItemId>,
}

/// Arguments for [`new`].
pub struct SetSlotAvm2ItemArgs {
    pub instruction: Option<Rc<Avm2Instruction>>,
    pub line_start_ins: Option<Rc<Avm2Instruction>>,
    pub scope: ItemId,
    pub slot_object: ItemId,
    pub slot_index: i32,
    pub slot_name_index: Option<i32>,
    pub value: Option<ItemId>,
    pub type_item: Option<ItemId>,
}

impl SetSlotAvm2Item {
    /// Constructs the item (Java constructor; the value
    /// is stored in the base `value` field as in Java).
    #[must_use]
    pub fn new(args: SetSlotAvm2ItemArgs) -> Self {
        let SetSlotAvm2ItemArgs {
            instruction,
            line_start_ins,
            scope,
            slot_object,
            slot_index,
            slot_name_index,
            value,
            type_item,
        } = args;
        Self {
            avm2: Avm2ItemBase::new_with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_ASSIGNMENT,
                value,
            ),
            slot_name_index,
            scope,
            declaration: None,
            slot_object,
            slot_index,
            compound_value: None,
            compound_operator: None,
            type_item,
        }
    }

    /// The assigned value (Java `getValue` / base
    /// `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<ItemId> {
        self.avm2.base.value
    }

    /// Slot name as string (Java `getNameAsStr`).
    #[must_use]
    pub fn get_name_as_str(&self, shared: &SharedContext, state: &RenderState) -> String {
        match self.slot_name_index {
            None => {
                let object = with_item(self.slot_object, |item| {
                    item.tokens(shared, state).render_as3()
                })
                .unwrap_or_default();
                format!("{object}.§§slot[{}]", self.slot_index)
            }
            Some(index) => match &shared.constants_avm2 {
                Some(constants) => constants.multiname_get_name(
                    index,
                    &state.used_deobfuscations,
                    &state.fully_qualified_names,
                    false,
                    true,
                ),
                None => String::new(),
            },
        }
    }

    /// Slot name tokens (Java `getName`).
    #[must_use]
    pub fn name_tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        ItemTokens::as3_expr(ItemTokens::as3_parsed(&self.get_name_as_str(shared, state)))
    }

    /// The corresponding get-slot item (Java
    /// `SetTypeAVM2Item.getObject`).
    #[must_use]
    pub fn get_object(&self) -> ItemId {
        alloc_current(Box::new(GetSlotAvm2Item::new(
            self.avm2.instruction.clone(),
            self.avm2.line_start_ins.clone(),
            self.scope,
            self.slot_object,
            self.slot_index,
            self.slot_name_index,
            self.type_item.map(clone_id).map(alloc_current),
        )))
    }

    /// Declaration (Java `getDeclaration`).
    #[must_use]
    pub fn get_declaration(&self) -> Option<&DeclarationAvm2Item> {
        self.declaration.as_deref()
    }

    /// Sets the declaration (Java `setDeclaration`).
    pub fn set_declaration(&mut self, declaration: Option<Box<DeclarationAvm2Item>>) {
        self.declaration = declaration;
    }

    /// Compound value (Java `getCompoundValue`).
    #[must_use]
    pub fn get_compound_value(&self) -> Option<ItemRc> {
        self.compound_value.map(must_rc)
    }

    /// Sets the compound value (Java `setCompoundValue`).
    pub fn set_compound_value(&mut self, value: Option<ItemId>) {
        self.compound_value = value;
    }

    /// Compound operator (Java `getCompoundOperator`).
    #[must_use]
    pub fn get_compound_operator(&self) -> Option<BinaryOperator> {
        self.compound_operator
    }

    /// Sets the compound operator (Java
    /// `setCompoundOperator`).
    pub fn set_compound_operator(&mut self, operator: Option<BinaryOperator>) {
        self.compound_operator = operator;
    }

    /// Java `hashCode()` (`29`-based over scope and slot
    /// index; scope hash via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 3;
        hash = 29 * hash + objects_hash_code(Some(self.scope));
        hash = 29 * hash + self.slot_index;
        hash
    }
}

impl SetSlotAvm2Item {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.scope);
        visitor.visit(self.slot_object);
        if let Some(value) = self.get_value() {
            visitor.visit(value);
        }
        if let Some(compound_value) = self.compound_value {
            visitor.visit(compound_value);
        }
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let local_name = self.get_name_as_str(shared, state);
        if let Some(value) = self.get_value().and_then(item_rc) {
            let rendered = value.tokens(shared, state).render_as3();
            if local_name == rendered {
                // Assigning parameters to activation reg.
                return ItemTokens::as3_expr(ItemTokens::as3_parsed(""));
            }
        }
        let target = ItemTokens::as3_parsed(&local_name);
        // Java SetTypeIns.handleSetCoerce(value, type).toString
        // (2-arg funnel) for the plain value.
        if let Some(compound_operator) = self.compound_operator {
            let value = self.compound_value.and_then(|value_id| {
                with_item(value_id, |value| {
                    value.tokens_try_with(value_id, shared, state, "", false)
                })
            });
            if let Some(op) = as3_assign_op(compound_operator) {
                let value_expr = as3_option_expr(value);
                return ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Assign {
                    op,
                    target: Box::new(target),
                    value: Box::new(value_expr),
                }));
            }
            let value_toks = value.as_ref().map_or_default(ItemTokens::render_as3);
            return ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Placeholder(format!(
                "{} {}= {value_toks}",
                ItemTokens::as3_expr(target.clone()).render_as3(),
                compound_operator.text()
            ))));
        }
        let value = self.get_value().and_then(|value| {
            with_item(handle_set_coerce(value, self.type_item), |item| {
                item.tokens_try_with(
                    handle_set_coerce(value, self.type_item),
                    shared,
                    state,
                    "",
                    false,
                )
            })
        });
        let value_expr = as3_option_expr(value);
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Assign {
            op: AssignOp::Eq,
            target: Box::new(target),
            value: Box::new(value_expr),
        }))
    }

    pub(crate) fn has_side_effect() -> bool {
        true
    }

    pub(crate) fn has_return_value() -> bool {
        false
    }

    pub(crate) fn return_type(&self, _self_id: ItemId) -> ItemId {
        match &self.type_item {
            Some(type_item) => *type_item,
            None => TypeItem::unbounded_boxed(),
        }
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<SetSlotAvm2Item>()
            .is_some_and(|other_item| {
                self.slot_index == other_item.slot_index
                    && objects_value_equals(self.scope, other_item.scope)
                    && match (self.get_value(), other_item.get_value()) {
                        (None, None) => true,
                        (Some(a), Some(b)) => objects_value_equals(a, b),
                        _ => false,
                    }
            })
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for SetSlotAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for SetSlotAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl SetTypeAvm2Item for SetSlotAvm2Item {
    fn get_object(&self) -> ItemId {
        self.get_object()
    }

    fn get_value(&self) -> Option<ItemId> {
        self.get_value()
    }

    fn get_declaration(&self) -> Option<&DeclarationAvm2Item> {
        self.get_declaration()
    }

    fn set_declaration(&mut self, declaration: Option<Box<DeclarationAvm2Item>>) {
        self.set_declaration(declaration);
    }

    fn get_compound_value(&self) -> Option<ItemRc> {
        self.get_compound_value()
    }

    fn set_compound_value(&mut self, value: Option<ItemId>) {
        self.set_compound_value(value);
    }

    fn set_compound_operator(&mut self, operator: Option<BinaryOperator>) {
        self.set_compound_operator(operator);
    }

    fn get_compound_operator(&self) -> Option<BinaryOperator> {
        self.get_compound_operator()
    }
}

impl AssignmentAvm2Item for SetSlotAvm2Item {
    fn get_object(&self) -> ItemId {
        self.get_object()
    }
}
