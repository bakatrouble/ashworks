// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of the string-comparison AS2 operations
//! (`StringEq/Ne/Lt/Le/Gt/GeActionItem`) plus
//! `InActionItem` and `InstanceOfActionItem` (split of
//! the `operations` package module; shared macro and
//! deviations in `comparisons`).
//!
//! Documented deviations: all items here report
//! `isCompileTime() == false` upstream (ported via the
//! macro's compile-time closure); `StringNe`, `In` and
//! `InstanceOf` have no Java `getResult` (the macro's
//! result closure returns `None`). `In`/`InstanceOf`
//! constructor parameters are named left/right here;
//! Java names them `name`/`object` and `value`/`type`.

use std::any::Any;

use crate::flash::EcmaValue;
use crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::flash::ecma::ecma_compare;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_EQUALITY, PRECEDENCE_RELATIONAL, TargetBase,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::comparison_macro::comparison_item;
use super::inverted::Inverted;

fn string_compare(left: &EcmaValue, right: &EcmaValue) -> std::cmp::Ordering {
    let left_text = EcmaValue::Str(left.to_string_value());
    let right_text = EcmaValue::Str(right.to_string_value());
    match ecma_compare(&left_text, &right_text) {
        Some(-1) => std::cmp::Ordering::Less,
        Some(1) => std::cmp::Ordering::Greater,
        _ => std::cmp::Ordering::Equal,
    }
}

comparison_item!(
    StringEqActionItem,
    PRECEDENCE_EQUALITY,
    "eq",
    Some("String".to_string()),
    Some("String".to_string()),
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| Some(EcmaValue::Bool(
        left.to_string_value() == right.to_string_value()
    )),
    |_bin: &BinaryOpItemBase| false,
    vec![crate::graph::unit_arena::alloc_source_box_current(
        Box::new(crate::flash::action::swf4::ActionStringEquals::new())
    )],
    plain,
    "String equals (Java `StringEqActionItem`)."
);
comparison_item!(
    StringNeActionItem,
    PRECEDENCE_EQUALITY,
    "ne",
    Some("String".to_string()),
    Some("String".to_string()),
    |_left: &EcmaValue, _right: &EcmaValue, _v2: bool| None,
    |_bin: &BinaryOpItemBase| false,
    vec![
        crate::graph::unit_arena::alloc_source_box_current(Box::new(
            crate::flash::action::swf4::ActionStringEquals::new()
        )),
        crate::graph::unit_arena::alloc_source_box_current(Box::new(
            crate::flash::action::swf4::ActionNot::new()
        )),
    ],
    plain,
    "String not equals (Java `StringNeActionItem`)."
);
comparison_item!(
    StringLtActionItem,
    PRECEDENCE_RELATIONAL,
    "lt",
    Some("String".to_string()),
    Some("String".to_string()),
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| Some(EcmaValue::Bool(
        string_compare(left, right) == std::cmp::Ordering::Less
    )),
    |_bin: &BinaryOpItemBase| false,
    vec![crate::graph::unit_arena::alloc_source_box_current(
        Box::new(crate::flash::action::swf4::ActionStringLess::new())
    )],
    plain,
    "String less (Java `StringLtActionItem`)."
);
comparison_item!(
    StringLeActionItem,
    PRECEDENCE_RELATIONAL,
    "le",
    Some("String".to_string()),
    Some("String".to_string()),
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| Some(EcmaValue::Bool(
        string_compare(left, right) != std::cmp::Ordering::Greater
    )),
    |_bin: &BinaryOpItemBase| false,
    vec![
        crate::graph::unit_arena::alloc_source_box_current(Box::new(
            crate::flash::action::swf6::ActionStringGreater::new()
        )),
        crate::graph::unit_arena::alloc_source_box_current(Box::new(
            crate::flash::action::swf4::ActionNot::new()
        )),
    ],
    plain,
    "String less or equals (Java `StringLeActionItem`)."
);
comparison_item!(
    StringGtActionItem,
    PRECEDENCE_RELATIONAL,
    "gt",
    Some("String".to_string()),
    Some("String".to_string()),
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| Some(EcmaValue::Bool(
        string_compare(left, right) == std::cmp::Ordering::Greater
    )),
    |_bin: &BinaryOpItemBase| false,
    vec![crate::graph::unit_arena::alloc_source_box_current(
        Box::new(crate::flash::action::swf6::ActionStringGreater::new())
    )],
    plain,
    "String greater (Java `StringGtActionItem`)."
);
comparison_item!(
    StringGeActionItem,
    PRECEDENCE_RELATIONAL,
    "ge",
    Some("String".to_string()),
    Some("String".to_string()),
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| Some(EcmaValue::Bool(
        string_compare(left, right) != std::cmp::Ordering::Less
    )),
    |_bin: &BinaryOpItemBase| false,
    vec![
        crate::graph::unit_arena::alloc_source_box_current(Box::new(
            crate::flash::action::swf4::ActionStringLess::new()
        )),
        crate::graph::unit_arena::alloc_source_box_current(Box::new(
            crate::flash::action::swf4::ActionNot::new()
        )),
    ],
    plain,
    "String greater or equals (Java `StringGeActionItem`)."
);
comparison_item!(
    InActionItem,
    PRECEDENCE_RELATIONAL,
    "in",
    None,
    None,
    |_left: &EcmaValue, _right: &EcmaValue, _v2: bool| None,
    |_bin: &BinaryOpItemBase| false,
    vec![],
    plain,
    "In (Java `InActionItem`)."
);
comparison_item!(
    InstanceOfActionItem,
    PRECEDENCE_RELATIONAL,
    "instanceof",
    None,
    None,
    |_left: &EcmaValue, _right: &EcmaValue, _v2: bool| None,
    |_bin: &BinaryOpItemBase| false,
    vec![crate::graph::unit_arena::alloc_source_box_current(
        Box::new(crate::flash::action::swf6::ActionInstanceOf::new())
    )],
    plain,
    "Instance of (Java `InstanceOfActionItem`)."
);

macro_rules! string_invert {
    ($name:ident, $target:ident) => {
        impl $name {
            /// Inverted form (Java `invert`).
            #[must_use]
            pub fn invert_item(&self) -> Box<dyn GraphTargetItem> {
                Box::new($target::new(
                    self.get_src(),
                    self.get_line_start_item(),
                    crate::graph::item_arena::clone_id(self.bin.left_side),
                    crate::graph::item_arena::clone_id(self.bin.right_side),
                ))
            }
        }
        impl Inverted for $name {
            fn invert(
                &self,
                _src: Option<crate::graph::item_arena::SourceId>,
                _self_id: crate::graph::item_arena::ItemId,
            ) -> crate::graph::item_arena::ItemId {
                crate::graph::item_arena::alloc_current(self.invert_item())
            }
        }
    };
}

string_invert!(StringEqActionItem, StringNeActionItem);
string_invert!(StringNeActionItem, StringEqActionItem);
string_invert!(StringLtActionItem, StringGeActionItem);
string_invert!(StringLeActionItem, StringGtActionItem);
string_invert!(StringGtActionItem, StringLeActionItem);
string_invert!(StringGeActionItem, StringLtActionItem);
