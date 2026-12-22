// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `TypeOfActionItem.java` and
//! `MBStringLengthActionItem.java` (grouped: both are
//! unary value items whose custom `appendTo`
//! precedence handling differs from the plain macro
//! items in `unary_action_items`; mapping recorded in
//! the port map).
//!
//! Documented deviations: `toSource` deferred;
//! `spaceBeforeCallParenthesis` landed (6e-110); `TypeOf.isCompileTime`'s
//! dependency-set cycle guard is dropped (port box
//! trees cannot cycle).

mod copy_impl;
use std::any::Any;

use crate::flash::EcmaValue;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, PRECEDENCE_UNARY, TargetBase,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};

/// Type-of (Java `TypeOfActionItem`).
#[derive(Debug)]
pub struct TypeOfActionItem {
    action_item: ActionItemBase,
}

impl TypeOfActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        value: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_UNARY,
                Some(value),
            ),
        }
    }

    /// The operand (Java `value` field; always set by
    /// the constructor).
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

    /// Java static result (`EcmaScript.type` name).
    #[must_use]
    pub fn java_get_result(value: &EcmaValue) -> EcmaValue {
        EcmaValue::Str(
            match value {
                EcmaValue::Str(_) => "string",
                EcmaValue::Bool(_) => "boolean",
                EcmaValue::Number(_) => "number",
                EcmaValue::Null => "null",
                EcmaValue::Undefined => "undefined",
                EcmaValue::Object(_)
                | EcmaValue::Array(_)
                | EcmaValue::NotCompileTime(_)
                | EcmaValue::Decimal(_) => "object",
                EcmaValue::Float4(_) => "float4",
            }
            .to_string(),
        )
    }
}

impl GraphTargetItem for TypeOfActionItem {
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
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let value_toks = self.value().tokens(local_data).render_as2();
        let body: String = if self.value().get_precedence() > PRECEDENCE_UNARY {
            format!("typeof ({value_toks})")
        } else {
            format!("typeof {value_toks}")
        };
        ItemTokens::literal_as2(&(body))
    }

    fn is_compile_time(&self) -> bool {
        self.value().is_compile_time()
    }

    fn get_result(&self) -> Option<EcmaValue> {
        let value = self.value().get_result()?;
        Some(Self::java_get_result(&value))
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
        other
            .as_any()
            .downcast_ref::<TypeOfActionItem>()
            .is_some_and(|other_item| self.value().item_equals(&other_item.value()))
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<TypeOfActionItem>()
            .is_some_and(|other_item| {
                crate::graph::graph_target_item::helpers::objects_value_equals_rc(
                    &self.value(),
                    &other_item.value(),
                )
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

impl ActionItem for TypeOfActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for TypeOfActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

/// MB string length (Java `MBStringLengthActionItem`).
#[derive(Debug)]
pub struct MBStringLengthActionItem {
    action_item: ActionItemBase,
}

impl MBStringLengthActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        value: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
                Some(value),
            ),
        }
    }

    /// The operand (Java `value` field; always set by
    /// the constructor).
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

impl GraphTargetItem for MBStringLengthActionItem {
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
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let value_toks = self.value().tokens(local_data).render_as2();
        let value_toks: String = if self.value().get_precedence() > PRECEDENCE_PRIMARY {
            format!("({value_toks})")
        } else {
            value_toks
        };
        ItemTokens::literal_as2(&format!("mblength({value_toks})"))
    }

    fn get_result(&self) -> Option<EcmaValue> {
        let value = self.value().get_result()?;
        let length = value.to_string_value().encode_utf16().count();
        Some(EcmaValue::Number(crate::flash::ecma::to_number_as2(
            &EcmaValue::Number(f64::from(i32::try_from(length).unwrap_or(i32::MAX))),
        )))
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
        other
            .as_any()
            .downcast_ref::<MBStringLengthActionItem>()
            .is_some_and(|other_item| self.value().item_equals(&other_item.value()))
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<MBStringLengthActionItem>()
            .is_some_and(|other_item| {
                crate::graph::graph_target_item::helpers::objects_value_equals_rc(
                    &self.value(),
                    &other_item.value(),
                )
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

impl ActionItem for MBStringLengthActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for MBStringLengthActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
