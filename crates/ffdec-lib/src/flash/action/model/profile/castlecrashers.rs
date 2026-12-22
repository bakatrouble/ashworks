// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.profile.castlecrashers.ToBooleanActionItem`.
//!
//! Documented deviations: `toSource` deferred with
//! `ActionSourceGenerator` (the port's item-wide
//! deferral); `spaceBeforeCallParenthesis` dropped
//! (no plain-core writer equivalent, as in the other
//! AS2 unary items).

use std::any::Any;

use crate::flash::EcmaValue;
use crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::flash::action::model::action_item::{ActionItem, ActionItemBase};
use crate::flash::ecma;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::not_item::NotItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// To-boolean conversion (Java `ToBooleanActionItem`).
#[derive(Debug)]
pub struct ToBooleanActionItem {
    action_item: ActionItemBase,
}

impl ToBooleanActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
        }
    }
}

impl ToBooleanActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
        }
    }
}

impl ToBooleanActionItem {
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

    /// Java static result (`EcmaScript.toBoolean`).
    #[must_use]
    pub fn java_get_result(value: &EcmaValue) -> EcmaValue {
        EcmaValue::Bool(ecma::to_boolean(value))
    }
}

impl GraphTargetItem for ToBooleanActionItem {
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

    fn get_needed_sources(&self) -> Vec<crate::graph::graph_source_item_pos::GraphSourceItemPos> {
        let mut ret: Vec<crate::graph::graph_source_item_pos::GraphSourceItemPos> = Vec::new();
        if let Some(src) = &self.base().src {
            ret.push(
                crate::graph::graph_source_item_pos::GraphSourceItemPos::new(*src, self.get_pos()),
            );
        }
        ret.extend(self.base().more_src.iter().map(|pos| {
            crate::graph::graph_source_item_pos::GraphSourceItemPos::new(pos.item, pos.pos)
        }));
        ret.extend(self.value().get_needed_sources());
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        ItemTokens::literal_as2(&format!(
            "Boolean({})",
            self.value().tokens(local_data).render_as2()
        ))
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
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::boolean()))
    }

    #[expect(
        clippy::expect_used,
        reason = "constructor always sets the wrapped value, as Java's super(value)"
    )]
    #[expect(
        clippy::similar_names,
        reason = "value id and its slot handle kept parallel"
    )]
    fn invert(
        &self,
        src: Option<crate::graph::item_arena::SourceId>,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        let value = self
            .action_item
            .base
            .value
            .expect("value set by constructor");
        let value_rc = crate::graph::unit_arena::must_rc(value);
        if crate::graph::graph::handle_loop_tail::is_logical_op_item(&**value_rc) {
            let value_src = value_rc.base().src;
            value_rc.invert(value_src, value)
        } else {
            crate::graph::item_arena::alloc_current(Box::new(NotItem::new(
                Some(ActionGraphTargetDialect::instance()),
                src,
                self.base().line_start_item,
                value,
            )))
        }
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<ToBooleanActionItem>()
            .is_some_and(|other_item| self.value().item_equals(&other_item.value()))
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<ToBooleanActionItem>()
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

impl ActionItem for ToBooleanActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for ToBooleanActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
