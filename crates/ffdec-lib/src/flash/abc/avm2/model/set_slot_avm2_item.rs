// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.SetSlotAVM2Item`
//! (Implements the ported `SetTypeAVM2Item` /
//! `AssignmentAVM2Item` clause traits, delegating to the
//! inherent accessors; `toSource` deferred with
//! `AVM2SourceGenerator`; `handleSetCoerce` insertion
//! deferred with
//! the coerce items, so the assigned value prints
//! directly. `getFirstPart` needs no override: the port
//! trait default already delegates to the base value.
//! The src-data name-equality early-out compares
//! rendered strings, as Java does via
//! `getSrcData().localName`.)
//!
//! Mapping: Java `slotName` holds an FFDec `Multiname`
//! object; the port stores its pool index
//! (`slot_name_index`, `None` for Java null).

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

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};
use super::clauses::assignment_avm2_item::AssignmentAvm2Item;
use super::clauses::declaration_avm2_item::DeclarationAvm2Item;
use super::get_slot_avm2_item::GetSlotAvm2Item;
use super::set_type_avm2_item::SetTypeAvm2Item;

/// Set-slot item (Java `SetSlotAVM2Item`).
#[derive(Debug)]
pub struct SetSlotAvm2Item {
    avm2: Avm2ItemBase,
    /// Slot multiname pool index (Java `slotName`;
    /// `None` for Java null).
    pub slot_name_index: Option<i32>,
    /// Scope (Java `scope`).
    pub scope: crate::graph::item_arena::ItemId,
    /// Declaration (Java `declaration`).
    pub declaration: Option<Box<DeclarationAvm2Item>>,
    /// Slot object (Java `slotObject`).
    pub slot_object: crate::graph::item_arena::ItemId,
    /// Slot index (Java `slotIndex`).
    pub slot_index: i32,
    /// Compound-assignment value (Java `compoundValue`).
    pub compound_value: Option<crate::graph::item_arena::ItemId>,
    /// Compound-assignment operator (Java
    /// `compoundOperator`).
    pub compound_operator: Option<String>,
    /// Declared type (Java `type`).
    pub type_item: Option<crate::graph::item_arena::ItemId>,
}

impl Clone for SetSlotAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            slot_name_index: self.slot_name_index,
            scope: self.scope,
            declaration: self
                .declaration
                .as_ref()
                .map(|item| Box::new((**item).clone())),
            slot_object: self.slot_object,
            slot_index: self.slot_index,
            compound_value: self.compound_value,
            compound_operator: self.compound_operator.clone(),
            type_item: self.type_item,
        }
    }
}

impl SetSlotAvm2Item {
    /// Constructs the item (Java constructor; the value
    /// is stored in the base `value` field as in Java).
    #[expect(clippy::too_many_arguments, reason = "Java constructor arity")]
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        scope: crate::graph::item_arena::ItemId,
        slot_object: crate::graph::item_arena::ItemId,
        slot_index: i32,
        slot_name_index: Option<i32>,
        value: Option<crate::graph::item_arena::ItemId>,
        type_item: Option<crate::graph::item_arena::ItemId>,
    ) -> Self {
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
    pub fn get_value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.avm2.base.value
    }

    /// Slot name as string (Java `getNameAsStr`).
    #[must_use]
    pub fn get_name_as_str(&self, local_data: &LocalData) -> String {
        match self.slot_name_index {
            None => {
                let object = crate::graph::item_arena::with_item(self.slot_object, |item| {
                    item.tokens(local_data).render_as3()
                })
                .unwrap_or_default();
                format!("{object}.§§slot[{}]", self.slot_index)
            }
            Some(index) => match &local_data.constants_avm2 {
                Some(constants) => constants.multiname_get_name(
                    index,
                    &local_data.used_deobfuscations,
                    &local_data.fully_qualified_names,
                    false,
                    true,
                ),
                None => String::new(),
            },
        }
    }

    /// Slot name tokens (Java `getName`).
    #[must_use]
    pub fn name_tokens(&self, local_data: &LocalData) -> crate::graph::item_tokens::ItemTokens {
        crate::graph::item_tokens::ItemTokens::literal_as3(&self.get_name_as_str(local_data))
    }

    /// The corresponding get-slot item (Java
    /// `SetTypeAVM2Item.getObject`).
    #[must_use]
    pub fn get_object(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(GetSlotAvm2Item::new(
            self.avm2.instruction.clone(),
            self.avm2.line_start_ins.clone(),
            self.scope,
            self.slot_object,
            self.slot_index,
            self.slot_name_index,
            self.type_item
                .map(crate::graph::item_arena::clone_id)
                .map(crate::graph::item_arena::alloc_current),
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

    /// Java `hashCode()` (`29`-based over scope and slot
    /// index; scope hash via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 3;
        hash =
            29 * hash + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.scope)));
        hash = 29 * hash + self.slot_index;
        hash
    }
}

impl GraphTargetItem for SetSlotAvm2Item {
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
        visitor.visit(self.scope);
        visitor.visit(self.slot_object);
        if let Some(value) = self.get_value() {
            visitor.visit(value);
        }
        if let Some(compound_value) = self.compound_value {
            visitor.visit(compound_value);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let local_name = self.get_name_as_str(local_data);
        if let Some(value) = self.get_value().and_then(crate::graph::item_arena::item_rc) {
            let rendered = value.tokens(local_data).render_as3();
            if local_name == rendered {
                // Assigning parameters to activation reg.
                return ItemTokens::literal_as3("");
            }
        }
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
                    |item| item.tokens_try_with(local_data, "", false),
                )
                .map_or_default(|tokens| tokens.render_as3())
            });
            format!(" = {value_toks}")
        };
        ItemTokens::literal_as3(&format!("{local_name}{tail}"))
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
        match &self.type_item {
            Some(type_item) => *type_item,
            None => crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed()),
        }
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(Self {
            avm2: self.avm2.clone(),
            slot_name_index: self.slot_name_index,
            scope: self.scope,
            declaration: self
                .declaration
                .as_ref()
                .map(|item| Box::new((**item).clone())),
            slot_object: self.slot_object,
            slot_index: self.slot_index,
            compound_value: self.compound_value,
            compound_operator: self.compound_operator.clone(),
            type_item: self.type_item,
        })
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<SetSlotAvm2Item>()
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

impl AssignmentAvm2Item for SetSlotAvm2Item {
    fn get_object(&self) -> crate::graph::item_arena::ItemId {
        self.get_object()
    }
}
