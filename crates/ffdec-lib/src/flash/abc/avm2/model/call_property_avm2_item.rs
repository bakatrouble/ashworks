// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.CallPropertyAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! `spaceBeforeCallParenthesis` / `allowWrapHere` have
//! no plain-core writer equivalents and are dropped).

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

use super::avm2_item::{Avm2Item, Avm2ItemBase, format_property_tokens, objects_hash_code};

/// Call-property item (Java `CallPropertyAVM2Item`).
#[derive(Debug)]
pub struct CallPropertyAvm2Item {
    avm2: Avm2ItemBase,
    /// Receiver (Java `receiver`).
    pub receiver: Box<dyn GraphTargetItem>,
    /// Property name (Java `propertyName`).
    pub property_name: Box<dyn GraphTargetItem>,
    /// Arguments (Java `arguments`).
    pub arguments: Vec<Box<dyn GraphTargetItem>>,
    /// Void-call flag (Java `isVoid`).
    pub is_void: bool,
    /// Declared type (Java `type`).
    pub type_item: Option<Box<dyn GraphTargetItem>>,
    /// Static flag (Java `isStatic`).
    pub is_static: bool,
}

impl Clone for CallPropertyAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            receiver: self.receiver.clone_box(),
            property_name: self.property_name.clone_box(),
            arguments: self
                .arguments
                .iter()
                .map(|argument| argument.clone_box())
                .collect(),
            is_void: self.is_void,
            type_item: self.type_item.as_ref().map(|item| item.clone_box()),
            is_static: self.is_static,
        }
    }
}

impl CallPropertyAvm2Item {
    /// Constructs the item (Java constructor).
    #[expect(clippy::too_many_arguments, reason = "Java constructor arity")]
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        is_void: bool,
        receiver: Box<dyn GraphTargetItem>,
        property_name: Box<dyn GraphTargetItem>,
        arguments: Vec<Box<dyn GraphTargetItem>>,
        type_item: Option<Box<dyn GraphTargetItem>>,
        is_static: bool,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            receiver,
            property_name,
            arguments,
            is_void,
            type_item,
            is_static,
        }
    }

    /// Java `hashCode()` (`17`-based over receiver,
    /// property name, arguments list hash, void flag;
    /// child hashes via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 5;
        hash = 17 * hash + objects_hash_code(Some(self.receiver.as_ref()));
        hash = 17 * hash + objects_hash_code(Some(self.property_name.as_ref()));
        let args_hash: i32 = self.arguments.iter().fold(1, |acc, arg| {
            31 * acc + objects_hash_code(Some(arg.as_ref()))
        });
        hash = 17 * hash + args_hash;
        hash = 17 * hash + i32::from(self.is_void);
        hash
    }
}

impl GraphTargetItem for CallPropertyAvm2Item {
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
        visitor.visit(self.property_name.as_ref());
        for argument in &self.arguments {
            visitor.visit(argument.as_ref());
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as3::Tokens::new();
        out.append(
            format_property_tokens(
                self.receiver.as_ref(),
                self.property_name.as_ref(),
                local_data,
                self.is_static,
                false,
            )
            .into_as3(),
        );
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
        match &self.type_item {
            Some(type_item) => type_item.clone_box(),
            None => TypeItem::unbounded_boxed(),
        }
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
            .downcast_ref::<CallPropertyAvm2Item>()
            .is_some_and(|other_item| {
                self.is_void == other_item.is_void
                    && objects_value_equals(self.receiver.as_ref(), other_item.receiver.as_ref())
                    && objects_value_equals(
                        self.property_name.as_ref(),
                        other_item.property_name.as_ref(),
                    )
                    && self.arguments.len() == other_item.arguments.len()
                    && self.arguments.iter().zip(other_item.arguments.iter()).all(
                        |(arg, other_arg)| objects_value_equals(arg.as_ref(), other_arg.as_ref()),
                    )
            })
    }
}

impl Avm2Item for CallPropertyAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for CallPropertyAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
