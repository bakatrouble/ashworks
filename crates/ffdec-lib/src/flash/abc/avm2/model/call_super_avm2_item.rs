// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.CallSuperAVM2Item`
//! (no `toSource` in Java; the Java `receiver.toString()`
//! comparison renders with an empty `LocalData`, as the
//! port helper does).

use genco::quote;
use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code, render_item_empty};
use super::find_property_avm2_item::FindPropertyAvm2Item;

/// Call-super item (Java `CallSuperAVM2Item`).
#[derive(Debug)]
pub struct CallSuperAvm2Item {
    avm2: Avm2ItemBase,
    /// Receiver (Java `receiver`).
    pub receiver: Box<dyn GraphTargetItem>,
    /// Multiname (Java `multiname`).
    pub multiname: Box<dyn GraphTargetItem>,
    /// Arguments (Java `arguments`).
    pub arguments: Vec<Box<dyn GraphTargetItem>>,
    /// Void-call flag (Java `isVoid`).
    pub is_void: bool,
}

impl Clone for CallSuperAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            receiver: self.receiver.clone_box(),
            multiname: self.multiname.clone_box(),
            arguments: self
                .arguments
                .iter()
                .map(|argument| argument.clone_box())
                .collect(),
            is_void: self.is_void,
        }
    }
}

impl CallSuperAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        is_void: bool,
        receiver: Box<dyn GraphTargetItem>,
        multiname: Box<dyn GraphTargetItem>,
        arguments: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            receiver,
            multiname,
            arguments,
            is_void,
        }
    }

    /// Java `hashCode()` (`53`-based over receiver,
    /// multiname, arguments list hash, void flag; child
    /// hashes via `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 7;
        hash = 53 * hash + objects_hash_code(Some(self.receiver.as_ref()));
        hash = 53 * hash + objects_hash_code(Some(self.multiname.as_ref()));
        let args_hash: i32 = self.arguments.iter().fold(1, |acc, arg| {
            31 * acc + objects_hash_code(Some(arg.as_ref()))
        });
        hash = 53 * hash + args_hash;
        hash = 53 * hash + i32::from(self.is_void);
        hash
    }
}

impl GraphTargetItem for CallSuperAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.receiver.as_ref());
        visitor.visit(self.multiname.as_ref());
        for argument in &self.arguments {
            visitor.visit(argument.as_ref());
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let multiname_toks = self.multiname.tokens(local_data).into_as3();
        let head: genco_lang_as3::Tokens = if render_item_empty(self.receiver.as_ref()) != "this"
            && self
                .receiver
                .get_through_duplicate()
                .as_ref()
                .as_any()
                .downcast_ref::<FindPropertyAvm2Item>()
                .is_none()
        {
            let receiver_toks = self.receiver.tokens(local_data).into_as3();
            quote!($receiver_toks.super.$multiname_toks)
        } else {
            quote!(super.$multiname_toks)
        };
        let args_toks: Vec<genco_lang_as3::Tokens> = self
            .arguments
            .iter()
            .map(|argument| argument.tokens(local_data).into_as3())
            .collect();
        ItemTokens::As3(quote!($head($(for argument in args_toks join (,) => $argument))))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        other
            .as_any()
            .downcast_ref::<CallSuperAvm2Item>()
            .is_some_and(|other_item| {
                self.is_void == other_item.is_void
                    && objects_value_equals(self.receiver.as_ref(), other_item.receiver.as_ref())
                    && objects_value_equals(self.multiname.as_ref(), other_item.multiname.as_ref())
                    && self.arguments.len() == other_item.arguments.len()
                    && self.arguments.iter().zip(other_item.arguments.iter()).all(
                        |(arg, other_arg)| objects_value_equals(arg.as_ref(), other_arg.as_ref()),
                    )
            })
    }
}

impl Avm2Item for CallSuperAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for CallSuperAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
