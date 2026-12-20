// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.ConstructSuperAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! the Java `object.toString()` comparison renders with
//! an empty `LocalData`, as the port helper does).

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

/// Construct-super item (Java `ConstructSuperAVM2Item`).
#[derive(Debug)]
pub struct ConstructSuperAvm2Item {
    avm2: Avm2ItemBase,
    /// Object (Java `object`).
    pub object: Box<dyn GraphTargetItem>,
    /// Arguments (Java `args`).
    pub args: Vec<Box<dyn GraphTargetItem>>,
}

impl Clone for ConstructSuperAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object.clone_box(),
            args: self.args.iter().map(|arg| arg.clone_box()).collect(),
        }
    }
}

impl ConstructSuperAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: Box<dyn GraphTargetItem>,
        args: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            object,
            args,
        }
    }

    /// Java `hashCode()` (`71`-based over object and
    /// args list hash; child hashes via
    /// `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 5;
        hash = 71 * hash + objects_hash_code(Some(self.object.as_ref()));
        let args_hash: i32 = self.args.iter().fold(1, |acc, arg| {
            31 * acc + objects_hash_code(Some(arg.as_ref()))
        });
        hash = 71 * hash + args_hash;
        hash
    }
}

impl GraphTargetItem for ConstructSuperAvm2Item {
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
        visitor.visit(self.object.as_ref());
        for arg in &self.args {
            visitor.visit(arg.as_ref());
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let args_toks: Vec<genco_lang_as3::Tokens> = self
            .args
            .iter()
            .map(|arg| arg.tokens(local_data).into_as3())
            .collect();
        let head: genco_lang_as3::Tokens = if render_item_empty(self.object.as_ref()) == "this" {
            quote!(super)
        } else {
            let object_toks = self.object.tokens(local_data).into_as3();
            quote!($object_toks.super)
        };
        ItemTokens::As3(quote!($head($(for arg in args_toks join (,) => $arg))))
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
            .downcast_ref::<ConstructSuperAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object.as_ref(), other_item.object.as_ref())
                    && self.args.len() == other_item.args.len()
                    && self
                        .args
                        .iter()
                        .zip(other_item.args.iter())
                        .all(|(arg, other_arg)| {
                            objects_value_equals(arg.as_ref(), other_arg.as_ref())
                        })
            })
    }
}

impl Avm2Item for ConstructSuperAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for ConstructSuperAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
