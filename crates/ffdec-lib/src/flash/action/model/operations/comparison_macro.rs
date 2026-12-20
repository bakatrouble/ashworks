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
        #[derive(Debug, Clone)]
        pub struct $name {
            bin: BinaryOpItemBase,
            pub version2: bool,
        }

        impl $name {
            /// Constructs the item (Java constructor).
            #[must_use]
            pub fn new(
                instruction: Option<Rc<dyn GraphSourceItem>>,
                line_start_ins: Option<Rc<dyn GraphSourceItem>>,
                left_side: Box<dyn GraphTargetItem>,
                right_side: Box<dyn GraphTargetItem>,
                version2: bool,
            ) -> Self {
                Self {
                    bin: BinaryOpItemBase::new(
                        Some(ActionGraphTargetDialect::instance()),
                        instruction,
                        line_start_ins,
                        $prec,
                        left_side,
                        right_side,
                        $op,
                        $cl,
                        $cr,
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

        impl GraphTargetItem for $name {
            fn as_any(&self) -> &dyn Any {
                self
            }

            fn as_any_mut(&mut self) -> &mut dyn Any {
                self
            }

            fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
                Some(self)
            }

            fn base(&self) -> &TargetBase {
                self.bin.base()
            }

            fn base_mut(&mut self) -> &mut TargetBase {
                self.bin.base_mut()
            }

            fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
                <BinaryOpItemBase as GraphTargetItem>::visit_children(&self.bin, visitor);
            }

            fn get_needed_sources(
                &self,
            ) -> Vec<crate::graph::graph_source_item_pos::GraphSourceItemPos> {
                self.binary_base().needed_sources(self)
            }

            fn tokens(&self, local_data: &LocalData) -> crate::graph::item_tokens::ItemTokens {
                let mut out = genco_lang_as2::Tokens::new();
                out.append(self.bin.tokens_binary(local_data).into_as2());
                crate::graph::item_tokens::ItemTokens::As2(out)
            }

            fn is_compile_time(&self) -> bool {
                ($ct)(&self.bin)
            }

            fn is_variable_computed(&self) -> bool {
                self.bin.is_variable_computed()
            }

            fn get_result(&self) -> Option<EcmaValue> {
                let left = self.bin.left_side.get_result()?;
                let right = self.bin.right_side.get_result()?;
                ($result)(&left, &right, self.version2_value())
            }

            fn has_side_effect(&self) -> bool {
                self.bin.has_side_effect()
            }

            fn get_first_part(&self) -> Option<crate::graph::graph_part::GraphPartRef> {
                self.bin.get_first_part()
            }

            fn has_return_value(&self) -> bool {
                true
            }

            fn return_type(&self) -> Box<dyn GraphTargetItem> {
                Box::new(TypeItem::boolean())
            }

            fn clone_box(&self) -> Box<dyn GraphTargetItem> {
                Box::new(self.clone())
            }

            fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
                other
                    .as_any()
                    .downcast_ref::<$name>()
                    .is_some_and(|other_item| self.bin.base_equals(&other_item.bin))
            }

            fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
                other
                    .as_any()
                    .downcast_ref::<$name>()
                    .is_some_and(|other_item| self.bin.base_value_equals(&other_item.bin))
            }
        }

        impl BinaryOp for $name {
            fn get_left_side(&self) -> &dyn GraphTargetItem {
                <BinaryOpItemBase as BinaryOp>::get_left_side(&self.bin)
            }

            fn get_right_side(&self) -> &dyn GraphTargetItem {
                <BinaryOpItemBase as BinaryOp>::get_right_side(&self.bin)
            }

            fn set_left_side(&mut self, value: Box<dyn GraphTargetItem>) {
                <BinaryOpItemBase as BinaryOp>::set_left_side(&mut self.bin, value);
            }

            fn set_right_side(&mut self, value: Box<dyn GraphTargetItem>) {
                <BinaryOpItemBase as BinaryOp>::set_right_side(&mut self.bin, value);
            }

            fn get_precedence(&self) -> i32 {
                <BinaryOpItemBase as BinaryOp>::get_precedence(&self.bin)
            }

            fn get_all_sub_items(&self) -> Vec<Box<dyn GraphTargetItem>> {
                <BinaryOpItemBase as BinaryOp>::get_all_sub_items(&self.bin)
            }

            fn get_operator(&self) -> &str {
                <BinaryOpItemBase as BinaryOp>::get_operator(&self.bin)
            }

            fn get_operator_instruction(&self) -> Vec<Rc<dyn GraphSourceItem>> {
                $op_actions
            }
        }

        impl SimpleValue for $name {
            fn is_simple_value(&self) -> bool {
                false
            }
        }
    };
    ($name:ident, $prec:expr, $op:expr, $cl:expr, $cr:expr, $result:expr, $ct:expr, $op_actions:expr, plain, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug, Clone)]
        pub struct $name {
            bin: BinaryOpItemBase,
        }

        impl $name {
            /// Constructs the item (Java constructor).
            #[must_use]
            pub fn new(
                instruction: Option<Rc<dyn GraphSourceItem>>,
                line_start_ins: Option<Rc<dyn GraphSourceItem>>,
                left_side: Box<dyn GraphTargetItem>,
                right_side: Box<dyn GraphTargetItem>,
            ) -> Self {
                Self {
                    bin: BinaryOpItemBase::new(
                        Some(ActionGraphTargetDialect::instance()),
                        instruction,
                        line_start_ins,
                        $prec,
                        left_side,
                        right_side,
                        $op,
                        $cl,
                        $cr,
                    ),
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
                false
            }
        }

        impl GraphTargetItem for $name {
            fn as_any(&self) -> &dyn Any {
                self
            }

            fn as_any_mut(&mut self) -> &mut dyn Any {
                self
            }

            fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
                Some(self)
            }

            fn base(&self) -> &TargetBase {
                self.bin.base()
            }

            fn base_mut(&mut self) -> &mut TargetBase {
                self.bin.base_mut()
            }

            fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
                <BinaryOpItemBase as GraphTargetItem>::visit_children(&self.bin, visitor);
            }

            fn get_needed_sources(
                &self,
            ) -> Vec<crate::graph::graph_source_item_pos::GraphSourceItemPos> {
                self.binary_base().needed_sources(self)
            }

            fn tokens(&self, local_data: &LocalData) -> crate::graph::item_tokens::ItemTokens {
                let mut out = genco_lang_as2::Tokens::new();
                out.append(self.bin.tokens_binary(local_data).into_as2());
                crate::graph::item_tokens::ItemTokens::As2(out)
            }

            fn is_compile_time(&self) -> bool {
                ($ct)(&self.bin)
            }

            fn is_variable_computed(&self) -> bool {
                self.bin.is_variable_computed()
            }

            fn get_result(&self) -> Option<EcmaValue> {
                let left = self.bin.left_side.get_result()?;
                let right = self.bin.right_side.get_result()?;
                ($result)(&left, &right, self.version2_value())
            }

            fn has_side_effect(&self) -> bool {
                self.bin.has_side_effect()
            }

            fn get_first_part(&self) -> Option<crate::graph::graph_part::GraphPartRef> {
                self.bin.get_first_part()
            }

            fn has_return_value(&self) -> bool {
                true
            }

            fn return_type(&self) -> Box<dyn GraphTargetItem> {
                Box::new(TypeItem::boolean())
            }

            fn clone_box(&self) -> Box<dyn GraphTargetItem> {
                Box::new(self.clone())
            }

            fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
                other
                    .as_any()
                    .downcast_ref::<$name>()
                    .is_some_and(|other_item| self.bin.base_equals(&other_item.bin))
            }

            fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
                other
                    .as_any()
                    .downcast_ref::<$name>()
                    .is_some_and(|other_item| self.bin.base_value_equals(&other_item.bin))
            }
        }

        impl BinaryOp for $name {
            fn get_left_side(&self) -> &dyn GraphTargetItem {
                <BinaryOpItemBase as BinaryOp>::get_left_side(&self.bin)
            }

            fn get_right_side(&self) -> &dyn GraphTargetItem {
                <BinaryOpItemBase as BinaryOp>::get_right_side(&self.bin)
            }

            fn set_left_side(&mut self, value: Box<dyn GraphTargetItem>) {
                <BinaryOpItemBase as BinaryOp>::set_left_side(&mut self.bin, value);
            }

            fn set_right_side(&mut self, value: Box<dyn GraphTargetItem>) {
                <BinaryOpItemBase as BinaryOp>::set_right_side(&mut self.bin, value);
            }

            fn get_precedence(&self) -> i32 {
                <BinaryOpItemBase as BinaryOp>::get_precedence(&self.bin)
            }

            fn get_all_sub_items(&self) -> Vec<Box<dyn GraphTargetItem>> {
                <BinaryOpItemBase as BinaryOp>::get_all_sub_items(&self.bin)
            }

            fn get_operator(&self) -> &str {
                <BinaryOpItemBase as BinaryOp>::get_operator(&self.bin)
            }

            fn get_operator_instruction(&self) -> Vec<Rc<dyn GraphSourceItem>> {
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
