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

use crate::flash::EcmaValue;
use crate::flash::action::swf4::push::{PushValue, RegisterNumber};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_ASSIGNMENT, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase, print_identifier};
use super::direct_value_action_item::DirectValueActionItem;
use super::set_type_action_item::SetTypeActionItem;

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
    pub compound_value: Option<crate::graph::item_arena::ItemId>,
    /// Compound operator text (Java
    /// `compoundOperator`).
    pub compound_operator: Option<String>,
    temp_register: i32,
}

impl StoreRegisterActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            register: self.register.clone(),
            define: self.define,
            temporary: self.temporary,
            compound_value: self.compound_value.map(|id| arena.copy_subtree(id)),
            compound_operator: self.compound_operator.clone(),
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
            compound_operator: self.compound_operator.clone(),
            temp_register: self.temp_register,
        }
    }
}

impl StoreRegisterActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        register: RegisterNumber,
        value: crate::graph::item_arena::ItemId,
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
    #[expect(
        clippy::expect_used,
        reason = "constructor always sets the wrapped value, as Java's super(value)"
    )]
    pub fn value(&self) -> crate::graph::item_arena::ItemRc {
        crate::graph::unit_arena::must_rc(
            self.action_item
                .base
                .value
                .expect("value set by constructor"),
        )
    }
}

impl GraphTargetItem for StoreRegisterActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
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
            let value_toks = self.value().tokens(local_data).render_as2();
            return ItemTokens::literal_as2(&(value_toks));
        }
        let printed = print_identifier(&self.register.translate());
        let head: String = if self.define {
            format!("var {printed}")
        } else {
            ItemTokens::literal_as2(&printed).render_as2()
        };
        let tail: String = if let Some(operator) = &self.compound_operator {
            let value_toks: String = self.compound_value.map_or_default(|__value_id| {
                crate::graph::item_arena::with_item(__value_id, |compound| {
                    compound.tokens(local_data).render_as2()
                })
                .unwrap_or_default()
            });
            format!(" {operator}= {value_toks}")
        } else {
            let value_is_undefined_direct = self
                .value()
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
                .is_some_and(|item| matches!(item.value, PushValue::Undefined));
            if value_is_undefined_direct {
                String::new()
            } else {
                format!(" = {}", self.value().tokens(local_data).render_as2())
            }
        };
        ItemTokens::literal_as2(&format!("{head}{tail}"))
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

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<StoreRegisterActionItem>() {
            Some(other_item) => {
                self.register == other_item.register
                    && self.value().item_equals(&other_item.value())
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<StoreRegisterActionItem>() {
            Some(other_item) => {
                self.register == other_item.register
                    && crate::graph::graph_target_item::helpers::objects_value_equals_rc(
                        &self.value(),
                        &other_item.value(),
                    )
            }
            None => false,
        }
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

impl ActionItem for StoreRegisterActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SetTypeActionItem for StoreRegisterActionItem {
    fn get_object(&self) -> crate::graph::item_arena::ItemId {
        self.get_object_item()
    }

    #[expect(
        clippy::expect_used,
        reason = "constructor always sets the wrapped value, as Java's super(value)"
    )]
    fn get_value(&self) -> crate::graph::item_arena::ItemId {
        self.action_item
            .base
            .value
            .expect("value set by constructor")
    }

    fn set_temp_register(&mut self, reg_index: i32) {
        self.temp_register = reg_index;
    }

    fn get_temp_register(&self) -> i32 {
        self.temp_register
    }

    fn set_value(&mut self, value: crate::graph::item_arena::ItemId) {
        self.action_item.base.value = Some(value);
    }

    fn get_compound_value(&self) -> Option<crate::graph::item_arena::ItemRc> {
        self.compound_value.map(crate::graph::unit_arena::must_rc)
    }

    fn set_compound_value(&mut self, value: Option<crate::graph::item_arena::ItemId>) {
        self.compound_value = value;
    }

    fn set_compound_operator(&mut self, operator: Option<String>) {
        self.compound_operator = operator;
    }

    fn get_compound_operator(&self) -> Option<&str> {
        self.compound_operator.as_deref()
    }
}

impl StoreRegisterActionItem {
    /// Object form (Java `getObject`: a direct-value
    /// item over the register; Java passes a null
    /// constant pool, ported as empty).
    #[must_use]
    pub fn get_object_item(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new(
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
