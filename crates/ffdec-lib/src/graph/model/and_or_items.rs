// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `com.jpexs.decompiler.graph.model.AndItem` and
//! `OrItem` — split note: the two Java files share one Rust
//! part-file because both are thin `BinaryOpItem` subclasses
//! differing only in operator/precedence. (Mapping recorded in the
//! port map: AndItem.java -> this file, OrItem.java -> this file.)

use std::any::Any;

use ash_ast::as2::ast::BinaryOperator;
use std::rc::Rc;

use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_LOGICALAND, PRECEDENCE_LOGICALOR, TargetBase,
};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::{BinaryOpItemBase, BinaryOpItemBaseArgs};
use crate::graph::model::compoundable_binary_op::CompoundableBinaryOp;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

macro_rules! logical_item {
    ($name:ident, $precedence:expr, $operator:expr, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug)]
        pub struct $name {
            bin: BinaryOpItemBase,
        }

        impl $name {
            /// Field-wise copy (explicit arena copy primitive).
            #[must_use]
            pub fn arena_copy(&self) -> Self {
                Self {
                    bin: self.bin.arena_copy(),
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
                    bin: self.bin.arena_copy_mapped(arena),
                }
            }
        }

        impl $name {
            /// Constructs the item (Java constructor: dialect, src,
            /// line-start, left, right; operator/coerces fixed).
            pub fn new(
                dialect: Option<Rc<dyn GraphTargetDialect>>,
                src: Option<crate::graph::item_arena::SourceId>,
                line_start_ins: Option<crate::graph::item_arena::SourceId>,
                left_side: crate::graph::item_arena::ItemId,
                right_side: crate::graph::item_arena::ItemId,
            ) -> Self {
                Self {
                    bin: BinaryOpItemBase::new(BinaryOpItemBaseArgs {
                        dialect,
                        instruction: src,
                        line_start_item: line_start_ins,
                        precedence: $precedence,
                        left_side,
                        right_side,
                        operator: $operator,
                        coerce_left: Some("Boolean".to_string()),
                        coerce_right: Some("Boolean".to_string()),
                    }),
                }
            }

            /// Shared binary-operation state.
            pub fn binary_base(&self) -> &BinaryOpItemBase {
                &self.bin
            }

            /// Mutable shared binary-operation state.
            pub fn binary_base_mut(&mut self) -> &mut BinaryOpItemBase {
                &mut self.bin
            }
        }

        impl SimpleValue for $name {
            fn is_simple_value(&self) -> bool {
                false
            }
        }

        impl GraphTargetItem for $name {
            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                self
            }

            fn as_any(&self) -> &dyn Any {
                self
            }

            fn get_through_not_compilable(&self, self_id: crate::graph::item_arena::ItemId) -> Option<crate::graph::item_arena::ItemId> {
                Some(self_id)
            }

            fn base(&self) -> &TargetBase {
                self.bin.base()
            }

            fn base_mut(&mut self) -> &mut TargetBase {
                self.bin.base_mut()
            }

            fn visit_children(
                &self,
                visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
            ) {
                <BinaryOpItemBase as GraphTargetItem>::visit_children(&self.bin, visitor);
            }

            fn get_needed_sources(
                &self,
            ) -> Vec<crate::graph::graph_source_item_pos::GraphSourceItemPos> {
                self.binary_base().needed_sources(self)
            }

            fn tokens(&self, local_data: &LocalData) -> ItemTokens {
                self.bin.tokens_binary(local_data)
            }

            fn is_compile_time(&self) -> bool {
                self.bin.is_compile_time()
            }

            fn is_variable_computed(&self) -> bool {
                self.bin.is_variable_computed()
            }

            fn has_side_effect(&self) -> bool {
                self.bin.has_side_effect()
            }

            fn get_first_part(&self) -> Option<GraphPartRef> {
                self.bin.get_first_part()
            }

            fn has_return_value(&self) -> bool {
                true
            }

            fn return_type(&self, _self_id: crate::graph::item_arena::ItemId) -> crate::graph::item_arena::ItemId {
                crate::graph::item_arena::alloc_current(Box::new(TypeItem::boolean()))
            }

            fn arena_deep_copy(&self, arena: &mut crate::graph::item_arena::ItemArena) -> crate::graph::item_arena::ItemId {
                let copied = self.arena_copy_mapped(arena);
                arena.alloc(Box::new(copied))
            }

            fn arena_shallow_copy(&self, arena: &mut crate::graph::item_arena::ItemArena) -> crate::graph::item_arena::ItemId {
                arena.alloc(Box::new(self.arena_copy()))
            }

            fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                match other.as_any().downcast_ref::<$name>() {
                    Some(other_item) => self.bin.base_equals(&other_item.bin),
                    None => false,
                }
            }

            fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                match other.as_any().downcast_ref::<$name>() {
                    Some(other_item) => self.bin.base_value_equals(&other_item.bin),
                    None => false,
                }
            }
        }

        impl BinaryOp for $name {
            fn get_left_side(&self) -> crate::graph::item_arena::ItemId {
                self.bin.get_left_side()
            }
            fn get_right_side(&self) -> crate::graph::item_arena::ItemId {
                self.bin.get_right_side()
            }
            fn set_left_side(&mut self, value: crate::graph::item_arena::ItemId) {
                self.bin.set_left_side(value);
            }
            fn set_right_side(&mut self, value: crate::graph::item_arena::ItemId) {
                self.bin.set_right_side(value);
            }
            fn get_precedence(&self) -> i32 {
                BinaryOp::get_precedence(&self.bin)
            }
            fn get_all_sub_items(&self) -> Vec<crate::graph::item_arena::ItemId> {
                // BinaryOp trait method (Java BinaryOpItem override);
                // qualified because GraphTargetItem also defines one.
                <BinaryOpItemBase as BinaryOp>::get_all_sub_items(&self.bin)
            }
            fn get_operator(&self) -> BinaryOperator {
                self.bin.get_operator()
            }
            fn get_operator_instruction(&self) -> Vec<crate::graph::item_arena::SourceId> {
                // Java AndItem/OrItem: empty list (//??? in source).
                Vec::new()
            }
        }

        impl CompoundableBinaryOp for $name {}
    };
}

logical_item!(
    AndItem,
    PRECEDENCE_LOGICALAND,
    BinaryOperator::LogicalAnd,
    "Logical AND (Java `AndItem`)."
);
logical_item!(
    OrItem,
    PRECEDENCE_LOGICALOR,
    BinaryOperator::LogicalOr,
    "Logical OR (Java `OrItem`)."
);
