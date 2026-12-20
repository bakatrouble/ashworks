// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.ConstructAVM2Item`
//! (`toSource` has no Java counterpart here — none
//! ported; `InitVectorAVM2Item` early-out waits for
//! that item; `spaceBeforeCallParenthesis` /
//! `allowWrapHere` dropped with the plain-core writer).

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

use super::avm2_item::{Avm2Item, Avm2ItemBase, get_definition_by_name_tokens, objects_hash_code};
use super::call_avm2_item::CallAvm2Item;
use super::call_method_avm2_item::CallMethodAvm2Item;
use super::call_property_avm2_item::CallPropertyAvm2Item;
use super::call_static_avm2_item::CallStaticAvm2Item;
use super::call_super_avm2_item::CallSuperAvm2Item;
use super::full_multiname_avm2_item::FullMultinameAvm2Item;
use super::get_property_avm2_item::GetPropertyAvm2Item;
use super::new_function_avm2_item::NewFunctionAvm2Item;

/// Construct item (Java `ConstructAVM2Item`).
#[derive(Debug)]
pub struct ConstructAvm2Item {
    avm2: Avm2ItemBase,
    /// Constructor object (Java `object`).
    pub object: Box<dyn GraphTargetItem>,
    /// Arguments (Java `args`).
    pub args: Vec<Box<dyn GraphTargetItem>>,
}

impl Clone for ConstructAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object.clone_box(),
            args: self.args.iter().map(|arg| arg.clone_box()).collect(),
        }
    }
}

impl ConstructAvm2Item {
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

    /// Java `hashCode()` (`59`-based over object and
    /// args list hash; child hashes via
    /// `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 7;
        hash = 59 * hash + objects_hash_code(Some(self.object.as_ref()));
        let args_hash: i32 = self.args.iter().fold(1, |acc, arg| {
            31 * acc + objects_hash_code(Some(arg.as_ref()))
        });
        hash = 59 * hash + args_hash;
        hash
    }
}

impl GraphTargetItem for ConstructAvm2Item {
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
        let mut out = genco_lang_as3::Tokens::new();
        let object_any = self.object.as_ref().as_any();
        if object_any.downcast_ref::<NewFunctionAvm2Item>().is_some() {
            out.append("new ");
            out.append(self.object.tokens(local_data).into_as3());
            return ItemTokens::As3(out);
        }
        out.append("new ");
        let object_is_call = object_any.downcast_ref::<CallAvm2Item>().is_some()
            || object_any.downcast_ref::<CallPropertyAvm2Item>().is_some()
            || object_any.downcast_ref::<CallMethodAvm2Item>().is_some()
            || object_any.downcast_ref::<CallStaticAvm2Item>().is_some()
            || object_any.downcast_ref::<CallSuperAvm2Item>().is_some();
        let mut is_get_definition = false;
        if let Some(get_property) = object_any.downcast_ref::<GetPropertyAvm2Item>()
            && let Some(fm) = get_property
                .property_name
                .as_ref()
                .as_any()
                .downcast_ref::<FullMultinameAvm2Item>()
            && let Some(definition) = get_definition_by_name_tokens(fm, local_data)
        {
            out.append(definition.into_as3());
            is_get_definition = true;
        }
        if !is_get_definition {
            let parenthesize = self.object.get_precedence() > PRECEDENCE_PRIMARY || object_is_call;
            if parenthesize {
                out.append("(");
            }
            out.append(self.object.tokens(local_data).into_as3());
            if parenthesize {
                out.append(")");
            }
        }
        // Java ConstructAVM2Item.appendTo (:121-124):
        // after the object (and spaceBeforeCallParenthesis,
        // which has no plain-core writer hook), an
        // InitVectorAVM2Item object returns without the
        // argument list.
        if object_any
            .downcast_ref::<super::init_vector_avm2_item::InitVectorAvm2Item>()
            .is_some()
        {
            return ItemTokens::As3(out);
        }
        out.append("(");
        for (i, arg) in self.args.iter().enumerate() {
            if i > 0 {
                out.append(",");
            }
            out.append(arg.tokens(local_data).into_as3());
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
        self.object.return_type()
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
            .downcast_ref::<ConstructAvm2Item>()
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
                    && match (&self.avm2.base.value, &other_item.avm2.base.value) {
                        (None, None) => true,
                        (Some(a), Some(b)) => objects_value_equals(a.as_ref(), b.as_ref()),
                        _ => false,
                    }
            })
    }
}

impl Avm2Item for ConstructAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for ConstructAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
