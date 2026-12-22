// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.SetLocalAVM2Item`
//! (Implements the ported `SetTypeAVM2Item` /
//! `AssignmentAVM2Item` clause traits, delegating to the
//! inherent accessors; `toSource` deferred with
//! `AVM2SourceGenerator`; the
//! `SetTypeIns.handleSetCoerce`
//! insertion is deferred with the coerce items, so the
//! assigned value prints directly. `getFirstPart` needs
//! no override: the port trait default already delegates
//! to the base value, matching the Java shape used by
//! sibling set items. Src-data `localName` assignment
//! is not ported, as in `LocalRegAVM2Item`.)

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::abc::avm2::instructions::set_type_ins::handle_set_coerce;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_ASSIGNMENT, PRECEDENCE_PRIMARY, TargetBase,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemArena, ItemId};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, local_reg_name};
use super::clauses::assignment_avm2_item::AssignmentAvm2Item;
use super::clauses::declaration_avm2_item::DeclarationAvm2Item;
use super::local_reg_avm2_item::LocalRegAvm2Item;
use super::set_type_avm2_item::SetTypeAvm2Item;

/// Set-local item (Java `SetLocalAVM2Item`).
#[derive(Debug)]
pub struct SetLocalAvm2Item {
    avm2: Avm2ItemBase,
    /// Register index (Java `regIndex`).
    pub reg_index: i32,
    /// Declaration (Java `declaration`).
    pub declaration: Option<Box<DeclarationAvm2Item>>,
    /// Compound-assignment value (Java `compoundValue`).
    pub compound_value: Option<crate::graph::item_arena::ItemId>,
    /// Compound-assignment operator (Java
    /// `compoundOperator`).
    pub compound_operator: Option<String>,
    /// Declared type (Java `type`).
    pub type_item: Option<crate::graph::item_arena::ItemId>,
    /// Hide-value flag (Java `hideValue`).
    pub hide_value: bool,
    /// Caused-by-duplicate flag (Java `causedByDup`).
    pub caused_by_dup: bool,
    /// Directly-caused-by-duplicate flag (Java
    /// `directlyCausedByDup`).
    pub directly_caused_by_dup: bool,
}

impl SetLocalAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            reg_index: self.reg_index,
            declaration: self
                .declaration
                .as_ref()
                .map(|v| Box::new(v.arena_copy_mapped(arena))),
            compound_value: self.compound_value.map(|id| arena.copy_subtree(id)),
            compound_operator: self.compound_operator.clone(),
            type_item: self.type_item.map(|id| arena.copy_subtree(id)),
            hide_value: self.hide_value,
            caused_by_dup: self.caused_by_dup,
            directly_caused_by_dup: self.directly_caused_by_dup,
        }
    }
}

impl SetLocalAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            reg_index: self.reg_index,
            declaration: self.declaration.as_ref().map(|v| Box::new(v.arena_copy())),
            compound_value: self.compound_value,
            compound_operator: self.compound_operator.clone(),
            type_item: self.type_item,
            hide_value: self.hide_value,
            caused_by_dup: self.caused_by_dup,
            directly_caused_by_dup: self.directly_caused_by_dup,
        }
    }
}

impl SetLocalAvm2Item {
    /// Constructs the item (Java constructor; the value
    /// is stored in the base `value` field as in Java).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        reg_index: i32,
        value: Option<crate::graph::item_arena::ItemId>,
        type_item: Option<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self::new_rc(instruction, line_start_ins, reg_index, value, type_item)
    }

    /// Constructs with a shared assigned value (Java
    /// constructor assignment shares the reference).
    #[must_use]
    pub fn new_rc(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        reg_index: i32,
        value: Option<crate::graph::item_arena::ItemId>,
        type_item: Option<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new_with_value_rc(
                instruction,
                line_start_ins,
                PRECEDENCE_ASSIGNMENT,
                value,
            ),
            reg_index,
            declaration: None,
            compound_value: None,
            compound_operator: None,
            type_item,
            hide_value: false,
            caused_by_dup: false,
            directly_caused_by_dup: false,
        }
    }

    /// The assigned value (Java `getValue` / base
    /// `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.avm2.base.value
    }

    /// The corresponding local-register item (Java
    /// `SetTypeAVM2Item.getObject`).
    #[must_use]
    pub fn get_object(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
            self.avm2.instruction.clone(),
            self.avm2.line_start_ins.clone(),
            self.reg_index,
            None,
            self.get_value().and_then(|__value_id| {
                crate::graph::item_arena::with_item(__value_id, |item| {
                    crate::graph::graph_target_item::GraphTargetItem::return_type(item, __value_id)
                })
            }),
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

    /// Java `hashCode()` (`67`-based over the register).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        67 * 7 + self.reg_index
    }
}

impl GraphTargetItem for SetLocalAvm2Item {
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
        // Java: super.visit (the base value), then the
        // compound value.
        if let Some(value) = self.get_value() {
            visitor.visit(value);
        }
        if let Some(compound_value) = self.compound_value {
            visitor.visit(compound_value);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let name = local_reg_name(
            &local_data.local_reg_names,
            self.reg_index,
            &local_data.used_deobfuscations,
        );
        if self.hide_value {
            return ItemTokens::literal_as3(&name);
        }
        // Java SetTypeIns.handleSetCoerce(value, type).toString
        // (2-arg funnel) for the plain value.
        let tail: String = if let Some(compound_operator) = &self.compound_operator {
            let value_toks: String = self.compound_value.map_or_default(|__value_id| {
                crate::graph::item_arena::with_item(__value_id, |value| {
                    value
                        .tokens_try_with(__value_id, local_data, "", false)
                        .render_as3()
                })
                .unwrap_or_default()
            });
            format!(" {compound_operator}= {value_toks}")
        } else {
            let value_toks: String = self.get_value().map_or_default(|value| {
                crate::graph::item_arena::with_item(
                    handle_set_coerce(value, self.type_item),
                    |item| {
                        item.tokens_try_with(
                            handle_set_coerce(value, self.type_item),
                            local_data,
                            "",
                            false,
                        )
                    },
                )
                .map_or_default(|tokens| tokens.render_as3())
            });
            format!(" = {value_toks}")
        };
        ItemTokens::literal_as3(&format!("{name}{tail}"))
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

    fn get_precedence(&self) -> i32 {
        if self.hide_value {
            PRECEDENCE_PRIMARY
        } else {
            self.avm2.base.precedence
        }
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
            .downcast_ref::<SetLocalAvm2Item>()
            .is_some_and(|other_item| {
                self.reg_index == other_item.reg_index
                    && match (self.get_value(), other_item.get_value()) {
                        (None, None) => true,
                        (Some(a), Some(b)) => {
                            crate::graph::graph_target_item::objects_value_equals(a, b)
                        }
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

impl Avm2Item for SetLocalAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for SetLocalAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl SetTypeAvm2Item for SetLocalAvm2Item {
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

impl AssignmentAvm2Item for SetLocalAvm2Item {
    fn get_object(&self) -> crate::graph::item_arena::ItemId {
        self.get_object()
    }
}
