// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of the unload/set-target command items
//! (`UnLoadMovie(NUM)`, `SetTarget2`).
//! `toSource` deferred throughout.
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! dropped (no plain-core writer equivalent).

use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{PRECEDENCE_PRIMARY, TargetBase, objects_value_equals};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};
use crate::graph::item_arena::ItemRc;

fn needed(item: &TargetBase, children: &[ItemRc]) -> Vec<GraphSourceItemPos> {
    let mut ret: Vec<GraphSourceItemPos> = Vec::new();
    if let Some(src) = &item.src {
        ret.push(GraphSourceItemPos::new(*src, item.pos));
    }
    ret.extend(
        item.more_src
            .iter()
            .map(|pos| GraphSourceItemPos::new(pos.item, pos.pos)),
    );
    for child in children {
        ret.extend(child.get_needed_sources());
    }
    ret
}

macro_rules! single_operand {
    ($name:ident, $printed:expr, $field:ident, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug)]
        pub struct $name {
            action_item: ActionItemBase,
            /// Operand (Java field).
            pub $field: crate::graph::item_arena::ItemId,
        }

        impl $name {
            /// Field-wise copy (explicit arena copy primitive).
            #[must_use]
            pub fn arena_copy(&self) -> Self {
                Self {
                    action_item: self.action_item.clone(),
                    $field: self.$field,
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
                    $field: arena.copy_subtree(self.$field),
                }
            }
        }

        impl $name {
            /// Constructs the item (Java constructor).
            #[must_use]
            pub fn new(
                instruction: Option<crate::graph::item_arena::SourceId>,
                line_start_ins: Option<crate::graph::item_arena::SourceId>,
                value: crate::graph::item_arena::ItemId,
            ) -> Self {
                Self {
                    action_item: ActionItemBase::with_precedence(
                        instruction,
                        line_start_ins,
                        PRECEDENCE_PRIMARY,
                    ),
                    $field: value,
                }
            }
        }

        impl $name {
            pub(crate) fn base(&self) -> &TargetBase {
                &self.action_item.base
            }

            pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
                &mut self.action_item.base
            }

            pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
                visitor.visit(self.$field);
            }

            pub(crate) fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
                needed(
                    self.base(),
                    &[crate::graph::unit_arena::must_rc(self.$field)],
                )
            }

            pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
                // Whole-template build lives in the shared
                // helper (quote! interpolation is unavailable
                // inside macro_rules on stable).
                let args = [crate::graph::item_arena::with_item(self.$field, |item| {
                    item.tokens(shared, state)
                })
                .unwrap_or_default()
                .render_as2()];
                ItemTokens::as2_expr(crate::flash::action::model::action_item::call_expr(
                    $printed, &args,
                ))
            }

            pub(crate) fn has_side_effect(&self) -> bool {
                true
            }

            pub(crate) fn has_return_value(&self) -> bool {
                false
            }

            pub(crate) fn return_type(
                &self,
                _self_id: crate::graph::item_arena::ItemId,
            ) -> crate::graph::item_arena::ItemId {
                TypeItem::unbounded_boxed()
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
                match other.as_item::<$name>() {
                    Some(other_item) => crate::graph::item_arena::with_item(self.$field, |item| {
                        item.item_equals(&crate::graph::unit_arena::must_rc(other_item.$field))
                    })
                    .unwrap_or_default(),
                    None => false,
                }
            }

            pub(crate) fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                match other.as_item::<$name>() {
                    Some(other_item) => objects_value_equals(self.$field, other_item.$field),
                    None => false,
                }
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

single_operand!(
    UnLoadMovieActionItem,
    "unloadMovie",
    target_string,
    "Unload movie (Java `UnLoadMovieActionItem`)."
);
single_operand!(
    UnLoadMovieNumActionItem,
    "unloadMovieNum",
    num,
    "Unload movie level (Java `UnLoadMovieNumActionItem`)."
);
single_operand!(
    SetTarget2ActionItem,
    "tellTarget",
    target,
    "Set target (variable form) (Java `SetTarget2ActionItem`)."
);
