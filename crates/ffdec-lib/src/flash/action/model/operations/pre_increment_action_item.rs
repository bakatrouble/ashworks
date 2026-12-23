// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `PreIncrementActionItem.java` and
//! `PreDecrementActionItem.java` (macro pair differing
//! only in operator/delta; `toSource` deferred with
//! `ActionSourceGenerator`).
//!
//! Documented deviations: Java's empty coerce ports as
//! `None` (as elsewhere); `getResult` requires the
//! operand result (Java `getResultAsNumber` on a null
//! result computes NaN ± 1 — the missing-result stance
//! applies); `returnType` falls back to unbounded when
//! the operand is absent (Java would throw).

use ash_ast::as3::ast::UnOp;

use crate::flash::EcmaValue;
use crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::flash::ecma::to_number_as2;
use crate::graph::graph_target_item::{PRECEDENCE_UNARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::model::unary_op::UnaryOp;
use crate::graph::model::unary_op_item::UnaryOpItemBase;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

macro_rules! pre_op_item {
    ($name:ident, $operator:expr, $delta:expr, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug)]
        pub struct $name {
            unary: UnaryOpItemBase,
        }

        impl $name {
            /// Field-wise copy (explicit arena copy primitive).
            #[must_use]
            pub fn arena_copy(&self) -> Self {
                Self {
                    unary: self.unary.arena_copy(),
                }
            }

            /// Field-wise mapped copy (sub-item ids remapped
            /// via `ItemArena::copy_subtree`).
            #[must_use]
            pub fn arena_copy_mapped(
                &self,
                arena: &mut crate::graph::item_arena::ItemArena,
            ) -> Self {
                Self {
                    unary: self.unary.arena_copy_mapped(arena),
                }
            }
        }

        impl $name {
            /// Constructs the item (Java constructor).
            #[must_use]
            pub fn new(
                instruction: Option<crate::graph::item_arena::SourceId>,
                line_start_ins: Option<crate::graph::item_arena::SourceId>,
                object: crate::graph::item_arena::ItemId,
            ) -> Self {
                Self {
                    unary: UnaryOpItemBase::new(
                        Some(ActionGraphTargetDialect::instance()),
                        instruction,
                        line_start_ins,
                        PRECEDENCE_UNARY,
                        Some(object),
                        $operator,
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

        impl $name {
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
                self.unary.is_compile_time()
            }

            pub(crate) fn is_variable_computed(&self) -> bool {
                self.unary.is_variable_computed()
            }

            pub(crate) fn get_result(&self) -> Option<EcmaValue> {
                let value = self
                    .unary
                    .value()
                    .and_then(crate::graph::item_arena::item_rc)?
                    .get_result()?;
                Some(EcmaValue::Number(to_number_as2(&value) + $delta))
            }

            pub(crate) fn has_side_effect(&self) -> bool {
                self.unary.has_side_effect()
            }

            pub(crate) fn get_first_part(&self) -> Option<crate::graph::graph_part::GraphPartRef> {
                self.unary.get_first_part()
            }

            pub(crate) fn has_return_value(&self) -> bool {
                true
            }

            pub(crate) fn return_type(
                &self,
                _self_id: crate::graph::item_arena::ItemId,
            ) -> crate::graph::item_arena::ItemId {
                match self.unary.value() {
                    Some(value_id) => crate::graph::item_arena::with_item(value_id, |item| {
                        item.return_type(value_id)
                    })
                    .unwrap_or_else(|| TypeItem::unbounded_boxed()),
                    None => TypeItem::unbounded_boxed(),
                }
            }

            pub(crate) fn arena_deep_copy(
                &self,
                arena: &mut crate::graph::item_arena::ItemArena,
            ) -> crate::graph::item_arena::ItemId {
                let copied = self.arena_copy_mapped(arena);
                arena.alloc(Box::new(copied))
            }

            pub(crate) fn arena_shallow_copy(
                &self,
                arena: &mut crate::graph::item_arena::ItemArena,
            ) -> crate::graph::item_arena::ItemId {
                arena.alloc(Box::new(self.arena_copy()))
            }

            pub(crate) fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                other
                    .as_item::<$name>()
                    .is_some_and(|other_item| self.unary.base_equals(&other_item.unary))
            }

            pub(crate) fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                other
                    .as_item::<$name>()
                    .is_some_and(|other_item| self.unary.base_value_equals(&other_item.unary))
            }
        }

        impl UnaryOp for $name {
            fn get_value(&self) -> Option<crate::graph::item_arena::ItemId> {
                <UnaryOpItemBase as UnaryOp>::get_value(&self.unary)
            }

            fn get_precedence(&self) -> i32 {
                <UnaryOpItemBase as UnaryOp>::get_precedence(&self.unary)
            }
        }

        impl SimpleValue for $name {
            fn is_simple_value(&self) -> bool {
                false
            }
        }
    };
}

pre_op_item!(
    PreIncrementActionItem,
    UnOp::PreInc,
    1.0,
    "Pre-increment (Java `PreIncrementActionItem`)."
);
pre_op_item!(
    PreDecrementActionItem,
    UnOp::PreDec,
    -1.0,
    "Pre-decrement (Java `PreDecrementActionItem`)."
);
