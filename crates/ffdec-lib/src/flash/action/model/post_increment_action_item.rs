// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `PostIncrementActionItem.java` and
//! `PostDecrementActionItem.java` (macro pair;
//! `toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `setValue` and the compound
//! accessors throw `UnsupportedOperationException`
//! upstream and panic here with the same messages;
//! `getResult` requires the operand result
//! (missing-result stance).

use std::any::Any;

use crate::flash::EcmaValue;
use crate::flash::action::swf4::push::PushValue;
use crate::flash::ecma::to_number_as2;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_POSTFIX, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};
use super::define_local_action_item::DefineLocalActionItem;
use super::direct_value_action_item::DirectValueActionItem;
use super::operations::{AddActionItem, SubtractActionItem};
use super::set_member_action_item::SetMemberActionItem;
use super::set_property_action_item::SetPropertyActionItem;
use super::set_type_action_item::SetTypeActionItem;
use super::set_variable_action_item::SetVariableActionItem;
use super::store_register_action_item::StoreRegisterActionItem;

macro_rules! post_op_item {
    ($name:ident, $suffix:expr, $value_ctor:expr, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug)]
        pub struct $name {
            action_item: ActionItemBase,
            /// Operand (Java `object`).
            pub object: crate::graph::item_arena::ItemId,
            temp_register: i32,
        }

        impl $name {
            /// Field-wise copy (explicit arena copy primitive).
            #[must_use]
            pub fn arena_copy(&self) -> Self {
                Self {
                    action_item: self.action_item.clone(),
                    object: self.object,
                    temp_register: self.temp_register,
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
                    object: arena.copy_subtree(self.object),
                    temp_register: self.temp_register,
                }
            }
        }

        impl $name {
            /// Constructs the item (Java constructor).
            #[must_use]
            pub fn new(
                instruction: Option<crate::graph::item_arena::SourceId>,
                line_start_ins: Option<crate::graph::item_arena::SourceId>,
                object: crate::graph::item_arena::ItemId,
            ) -> Self {
                Self {
                    action_item: ActionItemBase::with_precedence(
                        instruction,
                        line_start_ins,
                        PRECEDENCE_POSTFIX,
                    ),
                    object,
                    temp_register: -1,
                }
            }
        }

        impl Clone for $name {
            fn clone(&self) -> Self {
                Self {
                    action_item: self.action_item.clone(),
                    object: self.object,
                    temp_register: self.temp_register,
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
                visitor.visit(self.object);
            }

            fn tokens(&self, local_data: &LocalData) -> ItemTokens {
                // Whole-template build lives in the shared
                // helper (quote! interpolation is unavailable
                // inside macro_rules on stable).
                let object_toks = crate::graph::item_arena::with_item(self.object, |item| {
                    item.tokens(local_data)
                })
                .unwrap_or_default()
                .render_as2();
                ItemTokens::literal_as2(
                    &(crate::flash::action::model::action_item::post_op_tokens(
                        &object_toks,
                        $suffix,
                    )),
                )
            }

            fn get_result(&self) -> Option<EcmaValue> {
                let value =
                    crate::graph::item_arena::with_item(self.object, |item| item.get_result())
                        .unwrap_or_default()?;
                Some(EcmaValue::Number(to_number_as2(&value)))
            }

            fn has_side_effect(&self) -> bool {
                true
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
                    .is_some_and(|other_item| {
                        crate::graph::item_arena::with_item(self.object, |item| {
                            item.item_equals(&crate::graph::unit_arena::must_rc(other_item.object))
                        })
                        .unwrap_or_default()
                    })
            }

            fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                other
                    .as_any()
                    .downcast_ref::<$name>()
                    .is_some_and(|other_item| objects_value_equals(self.object, other_item.object))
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

        impl SetTypeActionItem for $name {
            fn get_object(&self) -> crate::graph::item_arena::ItemId {
                self.object
            }

            fn get_value(&self) -> crate::graph::item_arena::ItemId {
                ($value_ctor)(self.object)
            }

            fn set_temp_register(&mut self, reg_index: i32) {
                self.temp_register = reg_index;
            }

            fn get_temp_register(&self) -> i32 {
                self.temp_register
            }

            fn set_value(&mut self, _value: crate::graph::item_arena::ItemId) {
                panic!("Not supported yet.");
            }

            fn get_compound_value(&self) -> Option<crate::graph::item_arena::ItemRc> {
                panic!("Not supported.");
            }

            fn set_compound_value(&mut self, _value: Option<crate::graph::item_arena::ItemId>) {
                panic!("Not supported.");
            }

            fn set_compound_operator(&mut self, _operator: Option<String>) {
                panic!("Not supported.");
            }

            fn get_compound_operator(&self) -> Option<&str> {
                panic!("Not supported.");
            }
        }

        impl SimpleValue for $name {
            fn is_simple_value(&self) -> bool {
                false
            }
        }
    };
}

fn one_value() -> crate::graph::item_arena::ItemId {
    crate::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
        PushValue::Int(1),
    )))
}

post_op_item!(
    PostIncrementActionItem,
    "++",
    |object: crate::graph::item_arena::ItemId| -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(AddActionItem::new(
            None,
            None,
            object,
            one_value(),
            true,
        )))
    },
    "Post-increment (Java `PostIncrementActionItem`)."
);
post_op_item!(
    PostDecrementActionItem,
    "--",
    |object: crate::graph::item_arena::ItemId| -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(SubtractActionItem::new(
            None,
            None,
            object,
            one_value(),
        )))
    },
    "Post-decrement (Java `PostDecrementActionItem`)."
);

/// Whether `item` is a set-type action item (Java
/// `instanceof SetTypeActionItem`).
#[must_use]
pub fn is_set_type_action_item(item_id: crate::graph::item_arena::ItemId) -> bool {
    crate::graph::item_arena::with_item(item_id, |item| is_set_type_action_item_inner(item))
        .unwrap_or_default()
}

fn is_set_type_action_item_inner<T: GraphTargetItem + ?Sized>(item: &T) -> bool {
    let any = item.as_any();
    any.downcast_ref::<PostIncrementActionItem>().is_some()
        || any.downcast_ref::<PostDecrementActionItem>().is_some()
        || any.downcast_ref::<SetVariableActionItem>().is_some()
        || any.downcast_ref::<SetMemberActionItem>().is_some()
        || any.downcast_ref::<SetPropertyActionItem>().is_some()
        || any.downcast_ref::<StoreRegisterActionItem>().is_some()
        || any.downcast_ref::<DefineLocalActionItem>().is_some()
}
