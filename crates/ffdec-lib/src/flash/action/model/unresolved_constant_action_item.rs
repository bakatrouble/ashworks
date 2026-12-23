// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.UnresolvedConstantActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).

use crate::flash::EcmaValue;
use crate::graph::graph_target_item::{PRECEDENCE_PRIMARY, TargetBase};
use ash_ast::as2::ast::ExprKind as As2ExprKind;
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;

/// Unresolved constant (Java
/// `UnresolvedConstantActionItem`).
#[derive(Debug)]
pub struct UnresolvedConstantActionItem {
    action_item: ActionItemBase,
    /// Value computed through a register once resolved
    /// (Java `computedRegValue`).
    pub computed_reg_value: Option<ItemId>,
    index: i32,
}

impl UnresolvedConstantActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            computed_reg_value: self.computed_reg_value.map(|id| arena.copy_subtree(id)),
            index: self.index,
        }
    }
}

impl UnresolvedConstantActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            computed_reg_value: self.computed_reg_value,
            index: self.index,
        }
    }
}

impl UnresolvedConstantActionItem {
    /// Constructs from an index (Java `(int)`
    /// constructor).
    #[must_use]
    pub fn new_index(index: i32) -> Self {
        Self::new(None, None, 0, index)
    }

    /// Full constructor (Java `(instruction,
    /// lineStartIns, instructionPos, index)`).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        instruction_pos: i32,
        index: i32,
    ) -> Self {
        let mut action_item =
            ActionItemBase::with_precedence(instruction, line_start_ins, PRECEDENCE_PRIMARY);
        action_item.base.pos = instruction_pos;
        Self {
            action_item,
            computed_reg_value: None,
            index,
        }
    }

    /// Pool index (Java `getIndex`).
    #[must_use]
    pub fn get_index(&self) -> i32 {
        self.index
    }
}

impl UnresolvedConstantActionItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    pub(crate) fn tokens(&self, _shared: &SharedContext, _state: &RenderState) -> ItemTokens {
        ItemTokens::as2_expr(As2Spanned::new(
            As2Span::default(),
            As2ExprKind::PseudoCall {
                name: "§§constant".to_string(),
                args: vec![As2Spanned::new(
                    As2Span::default(),
                    As2ExprKind::Placeholder(self.index.to_string()),
                )],
            },
        ))
    }

    pub(crate) fn is_compile_time() -> bool {
        true
    }

    pub(crate) fn is_variable_computed(&self) -> bool {
        self.computed_reg_value.is_some()
    }

    pub(crate) fn get_result() -> EcmaValue {
        EcmaValue::Undefined
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<UnresolvedConstantActionItem>()
            .is_some_and(|other_item| self.index == other_item.index)
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        self.item_equals(other)
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl ActionItem for UnresolvedConstantActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for UnresolvedConstantActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
