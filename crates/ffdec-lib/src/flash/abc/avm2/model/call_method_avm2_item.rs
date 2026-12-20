// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.CallMethodAVM2Item`
//! (no `toSource` in Java; `spaceBeforeCallParenthesis`
//! / `allowWrapHere` have no plain-core writer
//! equivalents and are dropped).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::dotted_chain::java_string_hash;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};
use super::integer_value_avm2_item::IntegerValueAvm2Item;

/// Call-method item (Java `CallMethodAVM2Item`).
#[derive(Debug)]
pub struct CallMethodAvm2Item {
    avm2: Avm2ItemBase,
    /// Receiver (Java `receiver`).
    pub receiver: Box<dyn GraphTargetItem>,
    /// Method name (Java `methodName`).
    pub method_name: String,
    /// Arguments (Java `arguments`).
    pub arguments: Vec<Box<dyn GraphTargetItem>>,
}

impl Clone for CallMethodAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            receiver: self.receiver.clone_box(),
            method_name: self.method_name.clone(),
            arguments: self
                .arguments
                .iter()
                .map(|argument| argument.clone_box())
                .collect(),
        }
    }
}

impl CallMethodAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        receiver: Box<dyn GraphTargetItem>,
        method_name: String,
        arguments: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            receiver,
            method_name,
            arguments,
        }
    }

    /// Java `hashCode()` (`61`-based over receiver,
    /// method name, arguments list hash; child hashes
    /// via `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 7;
        hash = 61 * hash + objects_hash_code(Some(self.receiver.as_ref()));
        hash = 61 * hash + java_string_hash(&self.method_name);
        let args_hash: i32 = self.arguments.iter().fold(1, |acc, arg| {
            31 * acc + objects_hash_code(Some(arg.as_ref()))
        });
        hash = 61 * hash + args_hash;
        hash
    }
}

impl GraphTargetItem for CallMethodAvm2Item {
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
        for argument in &self.arguments {
            visitor.visit(argument.as_ref());
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as3::Tokens::new();
        if self.receiver.get_precedence() > PRECEDENCE_PRIMARY
            || self
                .receiver
                .as_ref()
                .as_any()
                .downcast_ref::<IntegerValueAvm2Item>()
                .is_some()
        {
            out.append("(");
            out.append(self.receiver.tokens(local_data).into_as3());
            out.append(")");
        } else {
            out.append(self.receiver.tokens(local_data).into_as3());
        }
        out.append(".");
        out.append(&self.method_name);
        out.append("(");
        for (i, argument) in self.arguments.iter().enumerate() {
            if i > 0 {
                out.append(",");
            }
            out.append(argument.tokens(local_data).into_as3());
        }
        out.append(")");
        ItemTokens::As3(out)
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        // Java: TypeItem.UNBOUNDED (marked FIXME upstream).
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
            .downcast_ref::<CallMethodAvm2Item>()
            .is_some_and(|other_item| {
                self.method_name == other_item.method_name
                    && objects_value_equals(self.receiver.as_ref(), other_item.receiver.as_ref())
                    && self.arguments.len() == other_item.arguments.len()
                    && self.arguments.iter().zip(other_item.arguments.iter()).all(
                        |(arg, other_arg)| objects_value_equals(arg.as_ref(), other_arg.as_ref()),
                    )
            })
    }
}

impl Avm2Item for CallMethodAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for CallMethodAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
