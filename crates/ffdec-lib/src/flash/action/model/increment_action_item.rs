// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `IncrementActionItem.java` and
//! `DecrementActionItem.java` (macro pair differing
//! only in the printed `+ 1`/`- 1` suffix and delta;
//! `toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviation: `getResult` requires the
//! operand result (missing-result stance).

use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::ecma::to_number_as2;
use crate::graph::graph_source_item::GraphSourceItem;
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
            pub object: Box<dyn GraphTargetItem>,
        }

        impl $name {
            /// Constructs the item (Java constructor).
            #[must_use]
            pub fn new(
                instruction: Option<Rc<dyn GraphSourceItem>>,
                line_start_ins: Option<Rc<dyn GraphSourceItem>>,
                object: Box<dyn GraphTargetItem>,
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
                    object: self.object.clone_box(),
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

            fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
                Some(self)
            }

            fn base(&self) -> &TargetBase {
                &self.action_item.base
            }

            fn base_mut(&mut self) -> &mut TargetBase {
                &mut self.action_item.base
            }

            fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
                visitor.visit(self.object.as_ref());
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
                ret.extend(self.object.get_needed_sources());
                ret
            }

            fn tokens(&self, local_data: &LocalData) -> ItemTokens {
                // Whole-template build lives in the shared
                // helper (quote! interpolation is unavailable
                // inside macro_rules on stable).
                let object_toks = self.object.tokens(local_data).render_as2();
                let wrap = self.object.get_precedence() > PRECEDENCE_ADDITIVE;
                ItemTokens::literal_as2(
                    &(crate::flash::action::model::action_item::pre_op_tokens(
                        &object_toks,
                        wrap,
                        $suffix,
                    )),
                )
            }

            fn is_compile_time(&self) -> bool {
                self.object.is_compile_time()
            }

            fn get_result(&self) -> Option<EcmaValue> {
                let value = self.object.get_result()?;
                Some(EcmaValue::Number(to_number_as2(&value) + $delta))
            }

            fn has_return_value(&self) -> bool {
                true
            }

            fn return_type(&self) -> Box<dyn GraphTargetItem> {
                TypeItem::unbounded_boxed()
            }

            fn clone_box(&self) -> Box<dyn GraphTargetItem> {
                Box::new(self.clone())
            }

            fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
                other
                    .as_any()
                    .downcast_ref::<$name>()
                    .is_some_and(|other_item| self.object.item_equals(other_item.object.as_ref()))
            }

            fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
                other
                    .as_any()
                    .downcast_ref::<$name>()
                    .is_some_and(|other_item| {
                        objects_value_equals(self.object.as_ref(), other_item.object.as_ref())
                    })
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
