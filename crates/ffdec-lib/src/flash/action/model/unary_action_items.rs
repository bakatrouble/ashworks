// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of the simple unary AS2 value items:
//! `ToNumberActionItem`, `ToStringActionItem`,
//! `ToIntegerActionItem`, `AsciiToCharActionItem`,
//! `CharToAsciiActionItem`, `MBAsciiToCharActionItem`,
//! `MBCharToAsciiActionItem`, `StringLengthActionItem`,
//! `TargetPathActionItem` (macro-generated thin
//! subclasses after the swf4 precedent; `TypeOf` and
//! `MBStringLength` carry custom append logic and
//! live in their own files).
//!
//! Documented deviations:
//! - `toSource` deferred with `ActionSourceGenerator`.
//! - `spaceBeforeCallParenthesis` landed in 6e-110
//!   (inert at shipped formatting defaults).
//! - `getResult` requires the operand result present
//!   (missing-result stance); `TargetPath` has no Java
//!   `getResult` and always yields `None`.
//! - `isCompileTime` is false except `CharToAscii`'s
//!   direct-string check, matching the Java overrides
//!   (the Java default for the rest is false).

use std::any::Any;

use crate::flash::EcmaValue;
use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};
use super::direct_value_action_item::DirectValueActionItem;

macro_rules! unary_value_item {
    ($name:ident, $printed:expr, $result:expr, $ct:expr, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug, Clone)]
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
                crate::graph::unit_arena::must_rc(
                    self.action_item
                        .base
                        .value
                        .expect("value set by constructor"),
                )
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
                if let Some(value_id) = self.base().value {
                    visitor.visit(value_id);
                }
            }

            fn tokens(&self, local_data: &LocalData) -> ItemTokens {
                // Whole-template build lives in the shared
                // helper (quote! interpolation is unavailable
                // inside macro_rules on stable).
                let args = [self.value().tokens(local_data).render_as2()];
                ItemTokens::literal_as2(
                    &(crate::flash::action::model::action_item::call_tokens($printed, &args)),
                )
            }

            fn is_compile_time(&self) -> bool {
                ($ct)(
                    self.action_item
                        .base
                        .value
                        .expect("value set by constructor"),
                )
            }

            fn get_result(&self) -> Option<EcmaValue> {
                let value = self.value().get_result()?;
                ($result)(&value)
            }

            fn has_return_value(&self) -> bool {
                true
            }

            fn return_type(
                &self,
                _self_id: crate::graph::item_arena::ItemId,
            ) -> crate::graph::item_arena::ItemId {
                TypeItem::unbounded_boxed()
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
                other
                    .as_any()
                    .downcast_ref::<$name>()
                    .is_some_and(|other_item| self.value().item_equals(&other_item.value()))
            }

            fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                other
                    .as_any()
                    .downcast_ref::<$name>()
                    .is_some_and(|other_item| {
                        crate::graph::graph_target_item::helpers::objects_value_equals_rc(
                            &self.value(),
                            &other_item.value(),
                        )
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

#[expect(
    clippy::unnecessary_wraps,
    reason = "uniform result-closure signature (macro result hook returns Option)"
)]
pub(crate) fn ascii_to_char_result(value: &EcmaValue) -> Option<EcmaValue> {
    let code = value.to_int32() & 0xffff;
    if code == 0 {
        return Some(EcmaValue::Str(String::new()));
    }
    let ch = char::from_u32(code.cast_unsigned()).unwrap_or('\0');
    Some(EcmaValue::Str(ch.to_string()))
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "uniform result-closure signature (macro result hook returns Option)"
)]
pub(crate) fn char_to_ascii_result(value: &EcmaValue) -> Option<EcmaValue> {
    let text = value.to_string_value();
    let first = text.encode_utf16().next().map_or(0, i32::from);
    Some(EcmaValue::Number(f64::from(first)))
}

fn char_to_ascii_compile_time(value: crate::graph::item_arena::ItemId) -> bool {
    crate::graph::item_arena::with_item(value, |value| {
        match value.as_any().downcast_ref::<DirectValueActionItem>() {
            Some(item) => {
                matches!(&item.value, PushValue::Str(text) if !text.is_empty())
            }
            None => false,
        }
    })
    .unwrap_or_default()
}

unary_value_item!(
    ToNumberActionItem,
    "Number",
    |value: &EcmaValue| Some(EcmaValue::Number(crate::flash::ecma::to_number_as2(value))),
    |_value: crate::graph::item_arena::ItemId| false,
    "To number (Java `ToNumberActionItem`)."
);
unary_value_item!(
    ToStringActionItem,
    "String",
    |value: &EcmaValue| Some(EcmaValue::Str(value.to_string_value())),
    |_value: crate::graph::item_arena::ItemId| false,
    "To string (Java `ToStringActionItem`)."
);
unary_value_item!(
    ToIntegerActionItem,
    "int",
    |value: &EcmaValue| Some(EcmaValue::Number(f64::from(value.to_int32()))),
    |_value: crate::graph::item_arena::ItemId| false,
    "To integer (Java `ToIntegerActionItem`)."
);
unary_value_item!(
    AsciiToCharActionItem,
    "chr",
    ascii_to_char_result,
    |_value: crate::graph::item_arena::ItemId| false,
    "ASCII to char (Java `AsciiToCharActionItem`)."
);
unary_value_item!(
    CharToAsciiActionItem,
    "ord",
    char_to_ascii_result,
    char_to_ascii_compile_time,
    "Char to ASCII (Java `CharToAsciiActionItem`)."
);
unary_value_item!(
    MBAsciiToCharActionItem,
    "mbchr",
    ascii_to_char_result,
    |_value: crate::graph::item_arena::ItemId| false,
    "MB ASCII to char (Java `MBAsciiToCharActionItem`)."
);
unary_value_item!(
    MBCharToAsciiActionItem,
    "mbord",
    char_to_ascii_result,
    |_value: crate::graph::item_arena::ItemId| false,
    "MB char to ASCII (Java `MBCharToAsciiActionItem`)."
);
unary_value_item!(
    StringLengthActionItem,
    "length",
    |value: &EcmaValue| Some(EcmaValue::Number(f64::from(
        i32::try_from(value.to_string_value().encode_utf16().count()).unwrap_or(0)
    ))),
    |_value: crate::graph::item_arena::ItemId| false,
    "String length (Java `StringLengthActionItem`)."
);
unary_value_item!(
    TargetPathActionItem,
    "targetPath",
    |_value: &EcmaValue| None,
    |_value: crate::graph::item_arena::ItemId| false,
    "Target path (Java `TargetPathActionItem`)."
);
