// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.SetSuperAVM2Item`
//! (Implements the ported `SetTypeAVM2Item` /
//! `AssignmentAVM2Item` clause traits, delegating to the
//! inherent accessors; no `toSource` in Java;
//! the `SetTypeIns.handleSetCoerce` insertion is
//! deferred with the coerce items, so the assigned
//! value prints directly. `getFirstPart` needs no
//! override: the port trait default already delegates
//! to the base value, as Java does here.)

mod copy_impl;
use std::any::Any;

use ash_ast::as2::ast::BinaryOperator;
use ash_ast::as3::ast::{
    AssignOp, Expr as As3Expr, ExprKind as As3ExprKind, Selector, SelectorKind,
};
use ash_ids::Symbol;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::abc::avm2::instructions::set_type_ins::handle_set_coerce;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_ASSIGNMENT, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::token_render::{as3_assign_op, as3_option_expr};
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code, render_item_empty};
use super::clauses::assignment_avm2_item::AssignmentAvm2Item;
use super::clauses::declaration_avm2_item::DeclarationAvm2Item;
use super::find_property_avm2_item::FindPropertyAvm2Item;
use super::get_super_avm2_item::GetSuperAvm2Item;
use super::set_type_avm2_item::SetTypeAvm2Item;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::clone_id;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// Set-super item (Java `SetSuperAVM2Item`).
#[derive(Debug)]
pub struct SetSuperAvm2Item {
    avm2: Avm2ItemBase,
    /// Object (Java `object`).
    pub object: ItemId,
    /// Property name (Java `propertyName`, typed
    /// `FullMultinameAVM2Item` in Java).
    pub property_name: ItemId,
    /// Declaration (Java `declaration`).
    pub declaration: Option<Box<DeclarationAvm2Item>>,
    /// Compound-assignment value (Java `compoundValue`).
    pub compound_value: Option<ItemId>,
    /// Compound-assignment operator (Java
    /// `compoundOperator`).
    pub compound_operator: Option<BinaryOperator>,
    /// Declared type (Java `type`).
    pub type_item: Option<ItemId>,
    /// Call type (Java `callType`).
    pub call_type: Option<ItemId>,
    /// Static flag (Java `isStatic`).
    pub is_static: bool,
}

/// Arguments for [`new`].
pub struct SetSuperAvm2ItemArgs {
    pub instruction: Option<Rc<Avm2Instruction>>,
    pub line_start_ins: Option<Rc<Avm2Instruction>>,
    pub value: Option<ItemId>,
    pub object: ItemId,
    pub property_name: ItemId,
    pub type_item: Option<ItemId>,
    pub call_type: Option<ItemId>,
    pub is_static: bool,
}

impl SetSuperAvm2Item {
    /// Constructs the item (Java constructor; the value
    /// is stored in the base `value` field as in Java).
    #[must_use]
    pub fn new(args: SetSuperAvm2ItemArgs) -> Self {
        let SetSuperAvm2ItemArgs {
            instruction,
            line_start_ins,
            value,
            object,
            property_name,
            type_item,
            call_type,
            is_static,
        } = args;
        Self {
            avm2: Avm2ItemBase::new_with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_ASSIGNMENT,
                value,
            ),
            object,
            property_name,
            declaration: None,
            compound_value: None,
            compound_operator: None,
            type_item,
            call_type,
            is_static,
        }
    }

    /// The assigned value (Java `getValue` / base
    /// `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<ItemId> {
        self.avm2.base.value
    }

    /// The corresponding get-super item (Java
    /// `SetTypeAVM2Item.getObject`).
    #[must_use]
    pub fn get_object(&self) -> ItemId {
        alloc_current(Box::new(GetSuperAvm2Item::new(
            self.avm2.instruction.clone(),
            self.avm2.line_start_ins.clone(),
            self.object,
            self.property_name,
            self.type_item.map(clone_id).map(alloc_current),
            self.call_type.map(clone_id).map(alloc_current),
            self.is_static,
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

    /// Java `hashCode()` (`67`-based over object and
    /// property name; child hashes via
    /// `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 5;
        hash = 67 * hash + objects_hash_code(Some(self.object));
        hash = 67 * hash + objects_hash_code(Some(self.property_name));
        hash
    }
}

impl GraphTargetItem for SetSuperAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&self, self_id: ItemId) -> Option<ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.object);
        visitor.visit(self.property_name);
        if let Some(value) = self.get_value() {
            visitor.visit(value);
        }
        if let Some(compound_value) = self.compound_value {
            visitor.visit(compound_value);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let object_is_find_prop = with_item(self.object, |item| {
            must_rc(item.get_through_duplicate(self.object))
                .as_any()
                .downcast_ref::<FindPropertyAvm2Item>()
                .is_some()
        })
        .unwrap_or_default();
        let base = if render_item_empty(self.object) != "this" && !object_is_find_prop {
            let object = with_item(self.object, |item| {
                item.tokens_try_with(self.object, local_data, "", false)
            })
            .map_or_else(
                || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
                ItemTokens::expr_as3,
            );
            As3Expr::spanless(As3ExprKind::Member {
                base: Box::new(object),
                selector: Selector::spanless(SelectorKind::Name(Symbol::intern("super"))),
            })
        } else {
            As3Expr::spanless(As3ExprKind::Super)
        };
        let property = with_item(self.property_name, |item| item.tokens(local_data)).map_or_else(
            || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
            ItemTokens::expr_as3,
        );
        let selector = match property.kind {
            As3ExprKind::Ident(name) => SelectorKind::Name(name),
            As3ExprKind::Qualified(q) => SelectorKind::Qualified(q),
            other => SelectorKind::Computed(Box::new(As3Expr::spanless(other))),
        };
        let target = As3Expr::spanless(As3ExprKind::Member {
            base: Box::new(base),
            selector: Selector::spanless(selector),
        });
        // Java SetTypeIns.handleSetCoerce(value, type).toString
        // (2-arg funnel) for the plain value.
        if let Some(compound_operator) = self.compound_operator {
            let value = self.compound_value.and_then(|value_id| {
                with_item(value_id, |value| {
                    value.tokens_try_with(value_id, local_data, "", false)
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
                item.tokens(local_data)
            })
        });
        let value_expr = as3_option_expr(value);
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Assign {
            op: AssignOp::Eq,
            target: Box::new(target),
            value: Box::new(value_expr),
        }))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self, self_id: ItemId) -> ItemId {
        match self.get_value() {
            Some(value_id) => {
                with_item(value_id, |item| item.return_type(value_id)).unwrap_or(self_id)
            }
            None => TypeItem::unbounded_boxed(),
        }
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<SetSuperAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object, other_item.object)
                    && objects_value_equals(self.property_name, other_item.property_name)
                    && match (self.get_value(), other_item.get_value()) {
                        (None, None) => true,
                        (Some(a), Some(b)) => objects_value_equals(a, b),
                        _ => false,
                    }
            })
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for SetSuperAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for SetSuperAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl SetTypeAvm2Item for SetSuperAvm2Item {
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

impl AssignmentAvm2Item for SetSuperAvm2Item {
    fn get_object(&self) -> ItemId {
        self.get_object()
    }
}
