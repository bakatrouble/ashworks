// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of the no-operand command items
//! (`NextFrame`, `PrevFrame`, `Play`, `Stop`,
//! `StopAllSounds`, `ToggleHighQuality`, `StopDrag`,
//! `EnumerationAssignmentValue` — macro group mirroring
//! the operations-batch precedent), plus
//! `toSource` deferred throughout.
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110).

use crate::graph::graph_target_item::{PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};

macro_rules! literal_command {
    ($name:ident, $printed:expr, $has_return:expr, $has_side:expr, $doc:expr) => {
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
            ) -> Self {
                Self {
                    action_item: ActionItemBase::with_precedence(
                        instruction,
                        line_start_ins,
                        PRECEDENCE_PRIMARY,
                    ),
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

            pub(crate) fn tokens(
                &self,
                _shared: &SharedContext,
                _state: &RenderState,
            ) -> ItemTokens {
                // Whole-template build lives in the shared
                // helper (quote! interpolation is unavailable
                // inside macro_rules on stable). Java
                // spaceBeforeCallParenthesis(0); the shared
                // macro also covers EnumerationAssignmentValue
                // (no upstream site; inert at shipped defaults).
                ItemTokens::as2_expr(crate::flash::action::model::action_item::call_expr(
                    $printed,
                    &[],
                ))
            }

            pub(crate) fn has_side_effect(&self) -> bool {
                $has_side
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
                other.as_item::<$name>().is_some()
            }

            pub(crate) fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                other.as_item::<$name>().is_some()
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

literal_command!(
    NextFrameActionItem,
    "nextFrame",
    false,
    true,
    "Next frame (Java `NextFrameActionItem`)."
);
literal_command!(
    PrevFrameActionItem,
    "prevFrame",
    false,
    true,
    "Previous frame (Java `PrevFrameActionItem`)."
);
literal_command!(
    PlayActionItem,
    "play",
    false,
    true,
    "Play (Java `PlayActionItem`)."
);
literal_command!(
    StopActionItem,
    "stop",
    false,
    true,
    "Stop (Java `StopActionItem`)."
);
literal_command!(
    StopAllSoundsActionItem,
    "stopAllSounds",
    false,
    true,
    "Stop all sounds (Java `StopAllSoundsActionItem`)."
);
literal_command!(
    ToggleHighQualityActionItem,
    "toggleHighQuality",
    false,
    true,
    "Toggle high quality (Java `ToggleHighQualityActionItem`)."
);
literal_command!(
    StopDragActionItem,
    "stopDrag",
    false,
    true,
    "Stop drag (Java `StopDragActionItem`)."
);
literal_command!(
    EnumerationAssignmentValueActionItem,
    "§§enum_assign",
    true,
    false,
    "Enumeration assignment value placeholder (Java `EnumerationAssignmentValueActionItem`)."
);
