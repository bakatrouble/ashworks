// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `IncrementActionItem.java` and
//! `DecrementActionItem.java` (macro pair differing
//! only in the printed `+ 1`/`- 1` suffix and delta;
//! `toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviation: `getResult` requires the
//! operand result (missing-result stance).

use std::any::Any;

use crate::flash::EcmaValue;
use crate::flash::ecma::to_number_as2;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_ADDITIVE, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};

macro_rules! inc_dec_item {
    ($name:ident, $suffix:expr, $delta:expr, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug)]
        pub struct $name {
            action_item: ActionItemBase,
            /// Operand (Java `object`).
            pub object: crate::graph::item_arena::ItemId,
        }

        impl $name {
            /// Field-wise copy (explicit arena copy primitive).
            #[must_use]
            pub fn arena_copy(&self) -> Self {
                Self {
                    action_item: self.action_item.clone(),
                    object: self.object,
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
                    action_item: self.action_item.clone(),
                    object: arena.copy_subtree(self.object),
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
                    action_item: ActionItemBase::with_precedence(
                        instruction,
                        line_start_ins,
                        PRECEDENCE_ADDITIVE,
                    ),
                    object,
                }
            }
        }

        impl Clone for $name {
            fn clone(&self) -> Self {
                Self {
                    action_item: self.action_item.clone(),
                    object: self.object,
                }
            }
        }

        impl GraphTargetItem for $name {
            fn as_any(&self) -> &dyn Any {
                self
            }

            fn as_any_mut(&mut self) -> &mut dyn Any {
                self
            }

            fn get_through_not_compilable(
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
                visitor.visit(self.object);
            }

            fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
                // Java: super.getNeededSources() (src +
                // moreSrc; no wrapped value here) plus the
                // operand's sources.
                let mut ret: Vec<GraphSourceItemPos> = Vec::new();
                if let Some(src) = &self.base().src {
                    ret.push(GraphSourceItemPos::new(src.clone(), self.get_pos()));
                }
                ret.extend(
                    self.base()
                        .more_src
                        .iter()
                        .map(|pos| GraphSourceItemPos::new(pos.item.clone(), pos.pos)),
                );
                ret.extend(
                    crate::graph::item_arena::with_item(self.object, |item| {
                        item.get_needed_sources()
                    })
                    .unwrap_or_default(),
                );
                ret
            }

            fn tokens(&self, local_data: &LocalData) -> ItemTokens {
                // Whole-template build lives in the shared
                // helper (quote! interpolation is unavailable
                // inside macro_rules on stable).
                let object_toks = crate::graph::item_arena::with_item(self.object, |item| {
                    item.tokens(local_data)
                })
                .unwrap_or_default()
                .render_as2();
                let wrap =
                    crate::graph::item_arena::with_item(self.object, |item| item.get_precedence())
                        .unwrap_or_default()
                        > PRECEDENCE_ADDITIVE;
                ItemTokens::literal_as2(
                    &(crate::flash::action::model::action_item::pre_op_tokens(
                        &object_toks,
                        wrap,
                        $suffix,
                    )),
                )
            }

            fn is_compile_time(&self) -> bool {
                crate::graph::item_arena::with_item(self.object, |item| item.is_compile_time())
                    .unwrap_or_default()
            }

            fn get_result(&self) -> Option<EcmaValue> {
                let value =
                    crate::graph::item_arena::with_item(self.object, |item| item.get_result())
                        .unwrap_or_default()?;
                Some(EcmaValue::Number(to_number_as2(&value) + $delta))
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

            fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                other
                    .as_any()
                    .downcast_ref::<$name>()
                    .is_some_and(|other_item| {
                        crate::graph::item_arena::with_item(self.object, |item| {
                            item.item_equals(&crate::graph::unit_arena::must_rc(other_item.object))
                        })
                        .unwrap_or_default()
                    })
            }

            fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                other
                    .as_any()
                    .downcast_ref::<$name>()
                    .is_some_and(|other_item| objects_value_equals(self.object, other_item.object))
            }
        }

        impl ActionItem for $name {
            fn action_item_base(&self) -> &ActionItemBase {
                &self.action_item
            }

            fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
                &mut self.action_item
            }
        }

        impl SimpleValue for $name {
            fn is_simple_value(&self) -> bool {
                false
            }
        }
    };
}

inc_dec_item!(
    IncrementActionItem,
    " + 1",
    1.0,
    "Increment (Java `IncrementActionItem`)."
);
inc_dec_item!(
    DecrementActionItem,
    " - 1",
    -1.0,
    "Decrement (Java `DecrementActionItem`)."
);
