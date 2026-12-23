// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.operations.TypeOfAVM2Item.java`

use ash_ast::as3::ast::UnOp;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{PRECEDENCE_UNARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;
use crate::graph::item_enum::GraphItem;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::model::unary_op::UnaryOp;
use crate::graph::model::unary_op_item::UnaryOpItemBase;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;
use crate::graph::unit_arena::alloc_source_current;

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
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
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
        value: ItemId,
    ) -> Self {
        Self {
            unary: UnaryOpItemBase::new(
                Some(Avm2GraphTargetDialect::instance()),
                instruction.map(|ins| alloc_source_current(ins)),
                line_start_ins.map(|ins| alloc_source_current(ins)),
                PRECEDENCE_UNARY,
                Some(value),
                UnOp::Typeof,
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

impl TypeOfAvm2Item {
    pub(crate) fn base(&self) -> &TargetBase {
        self.unary.base()
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        self.unary.base_mut()
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        self.unary.visit_children(visitor);
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        self.unary.tokens_unary(shared, state)
    }

    pub(crate) fn is_compile_time(&self) -> bool {
        // Java dependency-set guard has no port trait
        // equivalent; delegates to the value as Java's
        // fallback does.
        self.unary.get_value().is_some_and(|__value_id| {
            with_item(__value_id, GraphItem::is_compile_time).unwrap_or(false)
        })
    }

    pub(crate) fn get_result(&self) -> EcmaValue {
        // Java: EcmaScript.type(result) switch; a null
        // result types as NULL ("object"), mirrored here.
        let text =
            match self.unary.get_value().and_then(|__value_id| {
                with_item(__value_id, GraphItem::get_result).unwrap_or_default()
            }) {
                Some(EcmaValue::Undefined) => "undefined",
                Some(EcmaValue::Bool(_)) => "Boolean",
                Some(EcmaValue::Number(_)) => "number",
                Some(EcmaValue::Str(_)) => "string",
                _ => "object",
            };
        EcmaValue::Str(text.to_string())
    }

    pub(crate) fn has_side_effect(&self) -> bool {
        self.unary.has_side_effect()
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        alloc_current(Box::new(TypeItem::string()))
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<TypeOfAvm2Item>()
            .is_some_and(|other_item| self.unary.base_equals(&other_item.unary))
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<TypeOfAvm2Item>()
            .is_some_and(|other_item| self.unary.base_value_equals(&other_item.unary))
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl UnaryOp for TypeOfAvm2Item {
    fn get_value(&self) -> Option<ItemId> {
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
