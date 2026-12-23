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

use ash_ast::as2::ast::BinaryOperator;

use crate::graph::action_model::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::graph::ecma::ecma_compare;
use crate::graph::eval_value::EcmaValue;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_EQUALITY, PRECEDENCE_RELATIONAL, TargetBase,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_enum::GraphItem;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::{BinaryOpItemBase, BinaryOpItemBaseInputs};
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::comparison_macro2::comparison_item_plain;
use super::inverted::Inverted;
use crate::graph::action_wire::swf4::ActionNot;
use crate::graph::action_wire::swf4::ActionStringEquals;
use crate::graph::action_wire::swf4::ActionStringLess;
use crate::graph::action_wire::swf6::ActionInstanceOf;
use crate::graph::action_wire::swf6::ActionStringGreater;
use crate::graph::unit_arena::alloc_source_box_current;

fn string_compare(left: &EcmaValue, right: &EcmaValue) -> std::cmp::Ordering {
    let left_text = EcmaValue::Str(left.to_string_value());
    let right_text = EcmaValue::Str(right.to_string_value());
    match ecma_compare(&left_text, &right_text) {
        Some(-1) => std::cmp::Ordering::Less,
        Some(1) => std::cmp::Ordering::Greater,
        _ => std::cmp::Ordering::Equal,
    }
}

comparison_item_plain!(
    StringEqActionItem,
    PRECEDENCE_EQUALITY,
    BinaryOperator::StringEqual,
    Some("String".to_string()),
    Some("String".to_string()),
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| Some(EcmaValue::Bool(
        left.to_string_value() == right.to_string_value()
    )),
    |_bin: &BinaryOpItemBase| false,
    vec![alloc_source_box_current(
        Box::new(ActionStringEquals::new())
    )],
    plain,
    "String equals (Java `StringEqActionItem`)."
);
comparison_item_plain!(
    StringNeActionItem,
    PRECEDENCE_EQUALITY,
    BinaryOperator::StringNotEqual,
    Some("String".to_string()),
    Some("String".to_string()),
    |_left: &EcmaValue, _right: &EcmaValue, _v2: bool| None,
    |_bin: &BinaryOpItemBase| false,
    vec![
        alloc_source_box_current(Box::new(ActionStringEquals::new())),
        alloc_source_box_current(Box::new(ActionNot::new())),
    ],
    plain,
    "String not equals (Java `StringNeActionItem`)."
);
comparison_item_plain!(
    StringLtActionItem,
    PRECEDENCE_RELATIONAL,
    BinaryOperator::StringLessThan,
    Some("String".to_string()),
    Some("String".to_string()),
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| Some(EcmaValue::Bool(
        string_compare(left, right) == std::cmp::Ordering::Less
    )),
    |_bin: &BinaryOpItemBase| false,
    vec![alloc_source_box_current(Box::new(ActionStringLess::new()))],
    plain,
    "String less (Java `StringLtActionItem`)."
);
comparison_item_plain!(
    StringLeActionItem,
    PRECEDENCE_RELATIONAL,
    BinaryOperator::StringLessThanEqual,
    Some("String".to_string()),
    Some("String".to_string()),
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| Some(EcmaValue::Bool(
        string_compare(left, right) != std::cmp::Ordering::Greater
    )),
    |_bin: &BinaryOpItemBase| false,
    vec![
        alloc_source_box_current(Box::new(ActionStringGreater::new())),
        alloc_source_box_current(Box::new(ActionNot::new())),
    ],
    plain,
    "String less or equals (Java `StringLeActionItem`)."
);
comparison_item_plain!(
    StringGtActionItem,
    PRECEDENCE_RELATIONAL,
    BinaryOperator::StringGreaterThan,
    Some("String".to_string()),
    Some("String".to_string()),
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| Some(EcmaValue::Bool(
        string_compare(left, right) == std::cmp::Ordering::Greater
    )),
    |_bin: &BinaryOpItemBase| false,
    vec![alloc_source_box_current(Box::new(
        ActionStringGreater::new()
    ))],
    plain,
    "String greater (Java `StringGtActionItem`)."
);
comparison_item_plain!(
    StringGeActionItem,
    PRECEDENCE_RELATIONAL,
    BinaryOperator::StringGreaterThanEqual,
    Some("String".to_string()),
    Some("String".to_string()),
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| Some(EcmaValue::Bool(
        string_compare(left, right) != std::cmp::Ordering::Less
    )),
    |_bin: &BinaryOpItemBase| false,
    vec![
        alloc_source_box_current(Box::new(ActionStringLess::new())),
        alloc_source_box_current(Box::new(ActionNot::new())),
    ],
    plain,
    "String greater or equals (Java `StringGeActionItem`)."
);
comparison_item_plain!(
    InActionItem,
    PRECEDENCE_RELATIONAL,
    BinaryOperator::In,
    None,
    None,
    |_left: &EcmaValue, _right: &EcmaValue, _v2: bool| None,
    |_bin: &BinaryOpItemBase| false,
    vec![],
    plain,
    "In (Java `InActionItem`)."
);
comparison_item_plain!(
    InstanceOfActionItem,
    PRECEDENCE_RELATIONAL,
    BinaryOperator::InstanceOf,
    None,
    None,
    |_left: &EcmaValue, _right: &EcmaValue, _v2: bool| None,
    |_bin: &BinaryOpItemBase| false,
    vec![alloc_source_box_current(Box::new(ActionInstanceOf::new()))],
    plain,
    "Instance of (Java `InstanceOfActionItem`)."
);

macro_rules! string_invert {
    ($name:ident, $target:ident) => {
        impl $name {
            /// Inverted form (Java `invert`).
            #[must_use]
            pub fn invert_item(&self) -> GraphItem {
                GraphItem::from($target::new(
                    self.get_src(),
                    self.get_line_start_item(),
                    self.bin.left_side,
                    self.bin.right_side,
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
