// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `StringExtractActionItem.java` and
//! `MBStringExtractActionItem.java` (macro pair sharing
//! the static substring computation; `toSource`
//! deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110); substring
//! indexing operates on UTF-16 units as Java
//! `String.substring` does; `getResult` requires all
//! three operand results (missing-result stance).

use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};

/// Java static substring computation (`EcmaScript`
/// conversions, 1-based index clamped as upstream).
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Java (int) substring index arithmetic on UTF-16 lengths"
)]
pub fn substring_result(value: &EcmaValue, index: &EcmaValue, count: &EcmaValue) -> EcmaValue {
    let text = value.to_string_value();
    let units: Vec<u16> = text.encode_utf16().collect();
    let length = i32::try_from(units.len()).unwrap_or(i32::MAX);
    let mut idx = index.to_int32() - 1;
    if idx < 0 {
        idx = 0;
    } else if idx > length {
        return EcmaValue::Str(String::new());
    }
    let mut cnt = count.to_int32();
    if cnt < 0 {
        cnt = length;
    }
    let end = usize::try_from(idx + cnt)
        .unwrap_or(usize::MAX)
        .min(units.len());
    let start = usize::try_from(idx).unwrap_or(0);
    EcmaValue::Str(String::from_utf16_lossy(&units[start..end]))
}

macro_rules! string_extract_item {
    ($name:ident, $printed:expr, $space_arg:expr, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug)]
        pub struct $name {
            action_item: ActionItemBase,
            /// Start index, 1-based (Java `index`).
            pub index: Box<dyn GraphTargetItem>,
            /// Character count (Java `count`).
            pub count: Box<dyn GraphTargetItem>,
        }

        impl $name {
            /// Constructs the item (Java constructor;
            /// the string operand goes into the base
            /// value as in Java's `super(..., value)`).
            #[must_use]
            pub fn new(
                instruction: Option<Rc<dyn GraphSourceItem>>,
                line_start_ins: Option<Rc<dyn GraphSourceItem>>,
                value: Box<dyn GraphTargetItem>,
                index: Box<dyn GraphTargetItem>,
                count: Box<dyn GraphTargetItem>,
            ) -> Self {
                Self {
                    action_item: ActionItemBase::with_value(
                        instruction,
                        line_start_ins,
                        PRECEDENCE_PRIMARY,
                        Some(value),
                    ),
                    index,
                    count,
                }
            }

            /// The string operand (Java `value` field;
            /// always set by the constructor).
            #[must_use]
            #[allow(
                clippy::expect_used,
                reason = "constructor always sets the wrapped value, as Java's super(value)"
            )]
            pub fn value(&self) -> &dyn GraphTargetItem {
                self.action_item
                    .base
                    .value
                    .as_deref()
                    .expect("value set by constructor")
            }
        }

        impl Clone for $name {
            fn clone(&self) -> Self {
                Self {
                    action_item: self.action_item.clone(),
                    index: self.index.clone_box(),
                    count: self.count.clone_box(),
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
                visitor.visit(self.value());
                visitor.visit(self.index.as_ref());
                visitor.visit(self.count.as_ref());
            }

            fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
                // Java: super (base + value) plus index
                // and count sources.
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
                ret.extend(self.value().get_needed_sources());
                ret.extend(self.index.get_needed_sources());
                ret.extend(self.count.get_needed_sources());
                ret
            }

            fn append_to(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
                writer.append($printed);
                writer.space_before_call_parenthesis($space_arg);
                writer.append("(");
                self.value().append_to(writer, local_data);
                writer.append(",");
                self.index.append_to(writer, local_data);
                writer.append(",");
                self.count.append_to(writer, local_data);
                writer.append(")");
            }

            fn get_result(&self) -> Option<EcmaValue> {
                let value = self.value().get_result()?;
                let index = self.index.get_result()?;
                let count = self.count.get_result()?;
                Some(substring_result(&value, &index, &count))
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
                match other.as_any().downcast_ref::<$name>() {
                    Some(other_item) => {
                        self.value().item_equals(other_item.value())
                            && self.index.item_equals(other_item.index.as_ref())
                            && self.count.item_equals(other_item.count.as_ref())
                    }
                    None => false,
                }
            }

            fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
                match other.as_any().downcast_ref::<$name>() {
                    Some(other_item) => {
                        objects_value_equals(self.value(), other_item.value())
                            && objects_value_equals(self.index.as_ref(), other_item.index.as_ref())
                            && objects_value_equals(self.count.as_ref(), other_item.count.as_ref())
                    }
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

string_extract_item!(
    StringExtractActionItem,
    "substring",
    2,
    "String extract (Java `StringExtractActionItem`)."
);
string_extract_item!(
    MBStringExtractActionItem,
    "mbsubstring",
    3,
    "MB string extract (Java `MBStringExtractActionItem`)."
);
