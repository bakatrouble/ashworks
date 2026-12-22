// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.operations.TypeOfAVM2Item.java`
use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_UNARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::unary_op::UnaryOp;
use crate::graph::model::unary_op_item::UnaryOpItemBase;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// TypeOfAvm2Item (Java `TypeOfAVM2Item`).
#[derive(Debug)]
pub struct TypeOfAvm2Item {
    unary: UnaryOpItemBase,
}

impl TypeOfAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            unary: self.unary.arena_copy_mapped(arena),
        }
    }
}

impl TypeOfAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            unary: self.unary.arena_copy(),
        }
    }
}

impl TypeOfAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        value: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            unary: UnaryOpItemBase::new(
                Some(Avm2GraphTargetDialect::instance()),
                instruction.map(|ins| crate::graph::unit_arena::alloc_source_current(ins)),
                line_start_ins.map(|ins| crate::graph::unit_arena::alloc_source_current(ins)),
                PRECEDENCE_UNARY,
                Some(value),
                "typeof ",
                None,
            ),
        }
    }

    /// Shared unary-operation state.
    #[must_use]
    pub fn unary_base(&self) -> &UnaryOpItemBase {
        &self.unary
    }

    /// Mutable shared unary-operation state.
    pub fn unary_base_mut(&mut self) -> &mut UnaryOpItemBase {
        &mut self.unary
    }
}

impl GraphTargetItem for TypeOfAvm2Item {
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
        self.unary.base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.unary.base_mut()
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        <UnaryOpItemBase as GraphTargetItem>::visit_children(&self.unary, visitor);
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        self.unary.tokens_unary(local_data)
    }

    fn is_compile_time(&self) -> bool {
        // Java dependency-set guard has no port trait
        // equivalent; delegates to the value as Java's
        // fallback does.
        self.unary.get_value().is_some_and(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |item| {
                crate::graph::graph_target_item::GraphTargetItem::is_compile_time(item)
            })
            .unwrap_or(false)
        })
    }

    fn get_result(&self) -> Option<EcmaValue> {
        // Java: EcmaScript.type(result) switch; a null
        // result types as NULL ("object"), mirrored here.
        let text = match self.unary.get_value().and_then(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |item| {
                crate::graph::graph_target_item::GraphTargetItem::get_result(item)
            })
            .unwrap_or_default()
        }) {
            Some(EcmaValue::Undefined) => "undefined",
            Some(EcmaValue::Bool(_)) => "Boolean",
            Some(EcmaValue::Number(_)) => "number",
            Some(EcmaValue::Str(_)) => "string",
            _ => "object",
        };
        Some(EcmaValue::Str(text.to_string()))
    }

    fn has_side_effect(&self) -> bool {
        self.unary.has_side_effect()
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::string()))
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
            .downcast_ref::<TypeOfAvm2Item>()
            .is_some_and(|other_item| self.unary.base_equals(&other_item.unary))
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<TypeOfAvm2Item>()
            .is_some_and(|other_item| self.unary.base_value_equals(&other_item.unary))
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

impl UnaryOp for TypeOfAvm2Item {
    fn get_value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.unary.get_value()
    }

    fn get_precedence(&self) -> i32 {
        <UnaryOpItemBase as UnaryOp>::get_precedence(&self.unary)
    }
}

impl SimpleValue for TypeOfAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
