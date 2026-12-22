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

use std::any::Any;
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
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code, render_item_empty};
use super::clauses::assignment_avm2_item::AssignmentAvm2Item;
use super::clauses::declaration_avm2_item::DeclarationAvm2Item;
use super::find_property_avm2_item::FindPropertyAvm2Item;
use super::get_super_avm2_item::GetSuperAvm2Item;
use super::set_type_avm2_item::SetTypeAvm2Item;

/// Set-super item (Java `SetSuperAVM2Item`).
#[derive(Debug)]
pub struct SetSuperAvm2Item {
    avm2: Avm2ItemBase,
    /// Object (Java `object`).
    pub object: crate::graph::item_arena::ItemId,
    /// Property name (Java `propertyName`, typed
    /// `FullMultinameAVM2Item` in Java).
    pub property_name: crate::graph::item_arena::ItemId,
    /// Declaration (Java `declaration`).
    pub declaration: Option<Box<DeclarationAvm2Item>>,
    /// Compound-assignment value (Java `compoundValue`).
    pub compound_value: Option<crate::graph::item_arena::ItemId>,
    /// Compound-assignment operator (Java
    /// `compoundOperator`).
    pub compound_operator: Option<String>,
    /// Declared type (Java `type`).
    pub type_item: Option<crate::graph::item_arena::ItemId>,
    /// Call type (Java `callType`).
    pub call_type: Option<crate::graph::item_arena::ItemId>,
    /// Static flag (Java `isStatic`).
    pub is_static: bool,
}

impl Clone for SetSuperAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object,
            property_name: self.property_name,
            declaration: self
                .declaration
                .as_ref()
                .map(|item| Box::new((**item).clone())),
            compound_value: self.compound_value,
            compound_operator: self.compound_operator.clone(),
            type_item: self.type_item,
            call_type: self.call_type,
            is_static: self.is_static,
        }
    }
}

impl SetSuperAvm2Item {
    /// Constructs the item (Java constructor; the value
    /// is stored in the base `value` field as in Java).
    #[expect(clippy::too_many_arguments, reason = "Java constructor arity")]
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        value: Option<crate::graph::item_arena::ItemId>,
        object: crate::graph::item_arena::ItemId,
        property_name: crate::graph::item_arena::ItemId,
        type_item: Option<crate::graph::item_arena::ItemId>,
        call_type: Option<crate::graph::item_arena::ItemId>,
        is_static: bool,
    ) -> Self {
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
    pub fn get_value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.avm2.base.value
    }

    /// The corresponding get-super item (Java
    /// `SetTypeAVM2Item.getObject`).
    #[must_use]
    pub fn get_object(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(GetSuperAvm2Item::new(
            self.avm2.instruction.clone(),
            self.avm2.line_start_ins.clone(),
            self.object,
            self.property_name,
            self.type_item
                .map(crate::graph::item_arena::clone_id)
                .map(crate::graph::item_arena::alloc_current),
            self.call_type
                .map(crate::graph::item_arena::clone_id)
                .map(crate::graph::item_arena::alloc_current),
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
    pub fn get_compound_value(&self) -> Option<crate::graph::item_arena::ItemRc> {
        self.compound_value.map(crate::graph::unit_arena::must_rc)
    }

    /// Sets the compound value (Java `setCompoundValue`).
    pub fn set_compound_value(&mut self, value: Option<crate::graph::item_arena::ItemId>) {
        self.compound_value = value;
    }

    /// Compound operator (Java `getCompoundOperator`).
    #[must_use]
    pub fn get_compound_operator(&self) -> Option<&str> {
        self.compound_operator.as_deref()
    }

    /// Sets the compound operator (Java
    /// `setCompoundOperator`).
    pub fn set_compound_operator(&mut self, operator: Option<String>) {
        self.compound_operator = operator;
    }

    /// Java `hashCode()` (`67`-based over object and
    /// property name; child hashes via
    /// `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 5;
        hash =
            67 * hash + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.object)));
        hash = 67 * hash
            + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(
                self.property_name,
            )));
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

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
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
        let property_toks =
            crate::graph::item_arena::with_item(self.property_name, |item| item.tokens(local_data))
                .unwrap_or_default()
                .render_as3();
        let object_is_find_prop = crate::graph::item_arena::with_item(self.object, |item| {
            crate::graph::unit_arena::must_rc(item.get_through_duplicate(self.object))
                .as_any()
                .downcast_ref::<FindPropertyAvm2Item>()
                .is_some()
        })
        .unwrap_or_default();
        let head: String = if render_item_empty(&**crate::graph::unit_arena::must_rc(self.object))
            != "this"
            && !object_is_find_prop
        {
            let object_toks = crate::graph::item_arena::with_item(self.object, |item| {
                item.tokens_try_with(local_data, "", false).render_as3()
            })
            .unwrap_or_default();
            format!("{object_toks}.super.{property_toks}")
        } else {
            format!("super.{property_toks}")
        };
        // Java SetTypeIns.handleSetCoerce(value, type).toString
        // (2-arg funnel) for the plain value.
        let tail: String = if let Some(compound_operator) = &self.compound_operator {
            let value_toks: String = self.compound_value.map_or_default(|__value_id| {
                crate::graph::item_arena::with_item(__value_id, |value| {
                    value.tokens_try_with(local_data, "", false).render_as3()
                })
                .unwrap_or_default()
            });
            format!(" {compound_operator}= {value_toks}")
        } else {
            let value_toks: String = self.get_value().map_or_default(|value| {
                crate::graph::item_arena::with_item(
                    handle_set_coerce(value, self.type_item),
                    |item| item.tokens(local_data),
                )
                .map_or_default(|tokens| tokens.render_as3())
            });
            format!(" = {value_toks}")
        };
        ItemTokens::literal_as3(&format!("{head}{tail}"))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        match self.get_value() {
            Some(value_id) => {
                crate::graph::item_arena::with_item(value_id, |item| item.return_type(value_id))
                    .unwrap_or(self_id)
            }
            None => crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed()),
        }
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(Self {
            avm2: self.avm2.clone(),
            object: self.object,
            property_name: self.property_name,
            declaration: self
                .declaration
                .as_ref()
                .map(|item| Box::new((**item).clone())),
            compound_value: self.compound_value,
            compound_operator: self.compound_operator.clone(),
            type_item: self.type_item,
            call_type: self.call_type,
            is_static: self.is_static,
        })
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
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
    fn get_object(&self) -> crate::graph::item_arena::ItemId {
        self.get_object()
    }

    fn get_value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.get_value()
    }

    fn get_declaration(&self) -> Option<&DeclarationAvm2Item> {
        self.get_declaration()
    }

    fn set_declaration(&mut self, declaration: Option<Box<DeclarationAvm2Item>>) {
        self.set_declaration(declaration);
    }

    fn get_compound_value(&self) -> Option<crate::graph::item_arena::ItemRc> {
        self.get_compound_value()
    }

    fn set_compound_value(&mut self, value: Option<crate::graph::item_arena::ItemId>) {
        self.set_compound_value(value);
    }

    fn set_compound_operator(&mut self, operator: Option<String>) {
        self.set_compound_operator(operator);
    }

    fn get_compound_operator(&self) -> Option<&str> {
        self.get_compound_operator()
    }
}

impl AssignmentAvm2Item for SetSuperAvm2Item {
    fn get_object(&self) -> crate::graph::item_arena::ItemId {
        self.get_object()
    }
}
