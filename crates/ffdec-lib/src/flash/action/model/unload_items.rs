// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of the unload/set-target command items
//! (`UnLoadMovie(NUM)`, `SetTarget2`).
//! `toSource` deferred throughout.
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! dropped (no plain-core writer equivalent).

use std::any::Any;

use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};

fn needed<T: GraphTargetItem + ?Sized>(
    item: &T,
    children: &[crate::graph::item_arena::ItemRc],
) -> Vec<GraphSourceItemPos> {
    let mut ret: Vec<GraphSourceItemPos> = Vec::new();
    if let Some(src) = &item.base().src {
        ret.push(GraphSourceItemPos::new(*src, item.get_pos()));
    }
    ret.extend(
        item.base()
            .more_src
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

        impl Clone for $name {
            fn clone(&self) -> Self {
                Self {
                    action_item: self.action_item.clone(),
                    $field: self.$field,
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
                visitor.visit(self.$field);
            }

            fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
                needed(self, &[crate::graph::unit_arena::must_rc(self.$field)])
            }

            fn tokens(&self, local_data: &LocalData) -> ItemTokens {
                // Whole-template build lives in the shared
                // helper (quote! interpolation is unavailable
                // inside macro_rules on stable).
                let args = [crate::graph::item_arena::with_item(self.$field, |item| {
                    item.tokens(local_data)
                })
                .unwrap_or_default()
                .render_as2()];
                ItemTokens::literal_as2(
                    &(crate::flash::action::model::action_item::call_tokens($printed, &args)),
                )
            }

            fn has_side_effect(&self) -> bool {
                true
            }

            fn has_return_value(&self) -> bool {
                false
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
                match other.as_any().downcast_ref::<$name>() {
                    Some(other_item) => crate::graph::item_arena::with_item(self.$field, |item| {
                        item.item_equals(&crate::graph::unit_arena::must_rc(other_item.$field))
                    })
                    .unwrap_or_default(),
                    None => false,
                }
            }

            fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                match other.as_any().downcast_ref::<$name>() {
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
