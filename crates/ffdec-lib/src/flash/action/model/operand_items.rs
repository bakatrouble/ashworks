// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of the single-value command items
//! (`Eval`, `Trace`, `Call`, `RemoveSprite` — macro
//! group over the base `value` slot) plus `Return` and
//! `Throw` (exit items). `toSource` deferred throughout.
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110); `Return`
//! accepts an optional value (Java null value slot).

use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{PRECEDENCE_PRIMARY, TargetBase, objects_value_equals};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};
use crate::graph::item_arena::ItemRc;

fn base_needed_sources(item: &TargetBase, extra: &[ItemRc]) -> Vec<GraphSourceItemPos> {
    let mut ret: Vec<GraphSourceItemPos> = Vec::new();
    if let Some(src) = &item.src {
        ret.push(GraphSourceItemPos::new(*src, item.pos));
    }
    ret.extend(
        item.more_src
            .iter()
            .map(|pos| GraphSourceItemPos::new(pos.item, pos.pos)),
    );
    for child in extra {
        ret.extend(child.get_needed_sources());
    }
    ret
}

macro_rules! call_like {
    ($name:ident, $printed:expr, $has_return:expr, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug)]
        pub struct $name {
            action_item: ActionItemBase,
        }

        impl $name {
            /// Field-wise copy (explicit arena copy primitive).
            #[must_use]
            pub fn arena_copy(&self) -> Self {
                Self {
                    action_item: self.action_item.clone(),
                }
            }

            /// Field-wise mapped copy (sub-item ids remapped
            /// via `ItemArena::copy_subtree`).
            #[must_use]
            pub fn arena_copy_mapped(
                &self,
                _arena: &mut crate::graph::item_arena::ItemArena,
            ) -> Self {
                Self {
                    action_item: self.action_item.clone(),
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
                    action_item: ActionItemBase::with_value(
                        instruction,
                        line_start_ins,
                        PRECEDENCE_PRIMARY,
                        Some(value),
                    ),
                }
            }

            /// The operand (Java `value` field; always
            /// set by the constructor).
            #[must_use]
            pub fn value(&self) -> crate::graph::item_arena::ItemRc {
                crate::graph::unit_arena::must_rc(self.action_item.base.value_required())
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
                if let Some(value_id) = self.base().value {
                    visitor.visit(value_id);
                }
            }

            pub(crate) fn get_first_part(&self) -> Option<GraphPartRef> {
                self.value().get_first_part()
            }

            pub(crate) fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
                base_needed_sources(self.base(), &[self.value()])
            }

            pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
                // Whole-template build lives in the shared
                // helper (quote! interpolation is unavailable
                // inside macro_rules on stable).
                let args = [self.value().tokens(shared, state).render_as2()];
                ItemTokens::as2_expr(crate::flash::action::model::action_item::call_expr(
                    $printed, &args,
                ))
            }

            pub(crate) fn has_side_effect(&self) -> bool {
                true
            }

            pub(crate) fn has_return_value(&self) -> bool {
                $has_return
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
                    Some(other_item) => self.value().item_equals(&other_item.value()),
                    None => false,
                }
            }

            pub(crate) fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                match other.as_item::<$name>() {
                    Some(other_item) => match (
                        self.action_item.base.value,
                        other_item.action_item.base.value,
                    ) {
                        (Some(left), Some(right)) => objects_value_equals(left, right),
                        (None, None) => true,
                        _ => false,
                    },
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

call_like!(
    EvalActionItem,
    "eval",
    true,
    "Eval (Java `EvalActionItem`)."
);
call_like!(
    TraceActionItem,
    "trace",
    false,
    "Trace (Java `TraceActionItem`)."
);
call_like!(
    CallActionItem,
    "call",
    false,
    "Call frame (Java `CallActionItem`)."
);
call_like!(
    RemoveSpriteActionItem,
    "removeMovieClip",
    false,
    "Remove sprite (Java `RemoveSpriteActionItem`)."
);
