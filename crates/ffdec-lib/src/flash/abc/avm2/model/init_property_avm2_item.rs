// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.InitPropertyAVM2Item`
//! (Implements the ported `SetTypeAVM2Item` /
//! `AssignmentAVM2Item` clause traits, delegating to the
//! inherent accessors; `toSource` deferred with
//! `AVM2SourceGenerator`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_ASSIGNMENT, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, format_property_tokens, objects_hash_code};
use super::clauses::assignment_avm2_item::AssignmentAvm2Item;
use super::clauses::declaration_avm2_item::DeclarationAvm2Item;
use super::get_property_avm2_item::GetPropertyAvm2Item;
use super::set_type_avm2_item::SetTypeAvm2Item;

/// Init-property item (Java `InitPropertyAVM2Item`).
#[derive(Debug)]
pub struct InitPropertyAvm2Item {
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

impl InitPropertyAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: arena.copy_subtree(self.object),
            property_name: arena.copy_subtree(self.property_name),
            declaration: self
                .declaration
                .as_ref()
                .map(|v| Box::new(v.arena_copy_mapped(arena))),
            compound_value: self.compound_value.map(|id| arena.copy_subtree(id)),
            compound_operator: self.compound_operator.clone(),
            type_item: self.type_item.map(|id| arena.copy_subtree(id)),
            call_type: self.call_type.map(|id| arena.copy_subtree(id)),
            is_static: self.is_static,
        }
    }
}

impl InitPropertyAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object,
            property_name: self.property_name,
            declaration: self.declaration.as_ref().map(|v| Box::new(v.arena_copy())),
            compound_value: self.compound_value,
            compound_operator: self.compound_operator.clone(),
            type_item: self.type_item,
            call_type: self.call_type,
            is_static: self.is_static,
        }
    }
}

impl InitPropertyAvm2Item {
    /// Constructs the item (Java constructor; the value
    /// is stored in the base `value` field as in Java).
    #[must_use]
    #[expect(clippy::too_many_arguments, reason = "Java constructor arity")]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: crate::graph::item_arena::ItemId,
        property_name: crate::graph::item_arena::ItemId,
        value: Option<crate::graph::item_arena::ItemId>,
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

    /// The corresponding get-property item (Java
    /// `SetTypeAVM2Item.getObject`).
    #[must_use]
    pub fn get_object(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(GetPropertyAvm2Item::new(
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

    /// Declaration (Java `AssignmentAVM2Item
    /// .getDeclaration`).
    #[must_use]
    pub fn get_declaration(&self) -> Option<&DeclarationAvm2Item> {
        self.declaration.as_deref()
    }

    /// Sets the declaration (Java
    /// `AssignmentAVM2Item.setDeclaration`).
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

    /// Java `hashCode()` (`17`-based over object and
    /// property name; child hashes via
    /// `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 3;
        hash =
            17 * hash + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.object)));
        hash = 17 * hash
            + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(
                self.property_name,
            )));
        hash
    }
}

impl GraphTargetItem for InitPropertyAvm2Item {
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
        let head = format_property_tokens(
            self.object,
            self.property_name,
            local_data,
            self.is_static,
            false,
        )
        .render_as3();
        let tail: String = if let Some(compound_operator) = &self.compound_operator {
            let value_toks: String = self.compound_value.map_or_default(|__value_id| {
                crate::graph::item_arena::with_item(__value_id, |value| {
                    value.tokens(local_data).render_as3()
                })
                .unwrap_or_default()
            });
            format!(" {compound_operator}= {value_toks}")
        } else {
            let value_toks: String = self.get_value().map_or_default(|__value_id| {
                crate::graph::item_arena::with_item(__value_id, |value| {
                    value.tokens(local_data).render_as3()
                })
                .unwrap_or_default()
            });
            format!(" = {value_toks}")
        };
        ItemTokens::literal_as3(&format!("{head}{tail}"))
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

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<InitPropertyAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object, other_item.object)
                    && objects_value_equals(self.property_name, other_item.property_name)
            })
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

impl Avm2Item for InitPropertyAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for InitPropertyAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl SetTypeAvm2Item for InitPropertyAvm2Item {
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

impl AssignmentAvm2Item for InitPropertyAvm2Item {
    fn get_object(&self) -> crate::graph::item_arena::ItemId {
        self.get_object()
    }
}
