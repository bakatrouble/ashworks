// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.operations.UnPlusAVM2Item.java`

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
use crate::graph::item_arena::item_rc;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::model::unary_op::UnaryOp;
use crate::graph::model::unary_op_item::UnaryOpItemBase;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;
use crate::graph::unit_arena::alloc_source_current;

/// UnPlusAvm2Item (Java `UnPlusAVM2Item`).
#[derive(Debug)]
pub struct UnPlusAvm2Item {
    unary: UnaryOpItemBase,
}

impl UnPlusAvm2Item {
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

impl UnPlusAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            unary: self.unary.arena_copy(),
        }
    }
}

impl UnPlusAvm2Item {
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
                UnOp::Plus,
                Some("Number".to_string()),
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

impl UnPlusAvm2Item {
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

    pub(crate) fn get_result(&self) -> Option<EcmaValue> {
        let value = self.unary.get_value().and_then(item_rc)?;
        Some(EcmaValue::Number(value.get_result()?.to_number()))
    }

    pub(crate) fn has_side_effect(&self) -> bool {
        self.unary.has_side_effect()
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        alloc_current(Box::new(TypeItem::number()))
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<UnPlusAvm2Item>()
            .is_some_and(|other_item| self.unary.base_equals(&other_item.unary))
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<UnPlusAvm2Item>()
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

impl UnaryOp for UnPlusAvm2Item {
    fn get_value(&self) -> Option<ItemId> {
        self.unary.get_value()
    }

    fn get_precedence(&self) -> i32 {
        <UnaryOpItemBase as UnaryOp>::get_precedence(&self.unary)
    }
}

impl SimpleValue for UnPlusAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
