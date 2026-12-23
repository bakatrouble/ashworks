// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared `comparison_item!` macro for the AS2
//! comparison/string operations (split for the
//! <400-line layout limit; see `comparisons` module
//! doc). Two arms: `v2` (items with the Java
//! `version2` flag field/constructor parameter) and
//! `plain` (items without it).

macro_rules! comparison_item {
    ($name:ident, $prec:expr, $op:expr, $cl:expr, $cr:expr, $result:expr, $ct:expr, $op_actions:expr, v2, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug)]
        pub struct $name {
            bin: BinaryOpItemBase,
            pub version2: bool,
        }

        impl $name {
            /// Field-wise copy (explicit arena copy primitive).
            #[must_use]
            pub fn arena_copy(&self) -> Self {
                Self {
                    bin: self.bin.arena_copy(),
                    version2: self.version2,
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
                    version2: self.version2,
                }
            }
        }

        impl $name {
            /// Constructs the item (Java constructor).
            #[must_use]
            pub fn new(
                instruction: Option<crate::graph::item_arena::SourceId>,
                line_start_ins: Option<crate::graph::item_arena::SourceId>,
                left_side: crate::graph::item_arena::ItemId,
                right_side: crate::graph::item_arena::ItemId,
                version2: bool,
            ) -> Self {
                Self {
                    bin: BinaryOpItemBase::new(
                        $cr,
                        &BinaryOpItemBaseInputs {
                            dialect: Some(ActionGraphTargetDialect::instance()),
                            instruction,
                            line_start_item: line_start_ins,
                            precedence: $prec,
                            left_side,
                            right_side,
                            operator: $op,
                            coerce_left: $cl,
                        },
                    ),
                    version2,
                }
            }

            /// Shared binary-operation state.
            #[must_use]
            pub fn binary_base(&self) -> &BinaryOpItemBase {
                &self.bin
            }

            /// Mutable shared binary-operation state.
            pub fn binary_base_mut(&mut self) -> &mut BinaryOpItemBase {
                &mut self.bin
            }

            /// Whether this is the SWF5+ variant (Java
            /// `version2` field; `false` for items
            /// without the flag).
            #[must_use]
            pub fn version2_value(&self) -> bool {
                self.version2
            }
        }

        impl $name {
            pub(crate) fn base(&self) -> &TargetBase {
                self.bin.base()
            }

            pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
                self.bin.base_mut()
            }

            pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
                self.bin.visit_children(visitor);
            }

            pub(crate) fn get_needed_sources(
                &self,
            ) -> Vec<crate::graph::graph_source_item_pos::GraphSourceItemPos> {
                self.binary_base().needed_sources(self.base())
            }

            pub(crate) fn tokens(
                &self,
                shared: &SharedContext,
                state: &RenderState,
            ) -> crate::graph::item_tokens::ItemTokens {
                self.bin.tokens_binary(shared, state)
            }

            pub(crate) fn is_compile_time(&self) -> bool {
                ($ct)(&self.bin)
            }

            pub(crate) fn is_variable_computed(&self) -> bool {
                self.bin.is_variable_computed()
            }

            pub(crate) fn get_result(&self) -> Option<EcmaValue> {
                let left = crate::graph::item_arena::with_item(self.bin.left_side, |item| {
                    item.get_result()
                })
                .unwrap_or_default()?;
                let right = crate::graph::item_arena::with_item(self.bin.right_side, |item| {
                    item.get_result()
                })
                .unwrap_or_default()?;
                Some(($result)(&left, &right, self.version2_value()))
            }

            pub(crate) fn has_side_effect(&self) -> bool {
                self.bin.has_side_effect()
            }

            pub(crate) fn get_first_part(&self) -> Option<crate::graph::graph_part::GraphPartRef> {
                self.bin.get_first_part()
            }

            pub(crate) fn has_return_value(&self) -> bool {
                true
            }

            pub(crate) fn return_type(
                &self,
                _self_id: crate::graph::item_arena::ItemId,
            ) -> crate::graph::item_arena::ItemId {
                crate::graph::item_arena::alloc_current(Box::new(TypeItem::boolean()))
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
                    .is_some_and(|other_item| self.bin.base_equals(&other_item.bin))
            }

            pub(crate) fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                other
                    .as_item::<$name>()
                    .is_some_and(|other_item| self.bin.base_value_equals(&other_item.bin))
            }
        }

        impl BinaryOp for $name {
            fn get_left_side(&self) -> crate::graph::item_arena::ItemId {
                <BinaryOpItemBase as BinaryOp>::get_left_side(&self.bin)
            }

            fn get_right_side(&self) -> crate::graph::item_arena::ItemId {
                <BinaryOpItemBase as BinaryOp>::get_right_side(&self.bin)
            }

            fn set_left_side(&mut self, value: crate::graph::item_arena::ItemId) {
                <BinaryOpItemBase as BinaryOp>::set_left_side(&mut self.bin, value);
            }

            fn set_right_side(&mut self, value: crate::graph::item_arena::ItemId) {
                <BinaryOpItemBase as BinaryOp>::set_right_side(&mut self.bin, value);
            }

            fn get_precedence(&self) -> i32 {
                <BinaryOpItemBase as BinaryOp>::get_precedence(&self.bin)
            }

            fn get_all_sub_items(&self) -> Vec<crate::graph::item_arena::ItemId> {
                <BinaryOpItemBase as BinaryOp>::get_all_sub_items(&self.bin)
            }

            fn get_operator(&self) -> BinaryOperator {
                <BinaryOpItemBase as BinaryOp>::get_operator(&self.bin)
            }

            fn get_operator_instruction(&self) -> Vec<crate::graph::item_arena::SourceId> {
                $op_actions
            }
        }

        impl SimpleValue for $name {
            fn is_simple_value(&self) -> bool {
                false
            }
        }
    };
}

pub(crate) use comparison_item;
