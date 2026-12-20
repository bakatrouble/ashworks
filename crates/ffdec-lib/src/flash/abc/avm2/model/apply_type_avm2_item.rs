// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.ApplyTypeAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`; the
//! Java `toString()` convenience form is not ported —
//! printing goes through `appendTo`/`format!` via the
//! writer in the port).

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

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};
use super::null_avm2_item::NullAvm2Item;

/// Generic type application item (Java
/// `ApplyTypeAVM2Item`).
#[derive(Debug)]
pub struct ApplyTypeAvm2Item {
    avm2: Avm2ItemBase,
    /// Applied-to object (Java `object`).
    pub object: Box<dyn GraphTargetItem>,
    /// Type parameters (Java `params`).
    pub params: Vec<Box<dyn GraphTargetItem>>,
}

impl Clone for ApplyTypeAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object.clone_box(),
            params: self.params.iter().map(|param| param.clone_box()).collect(),
        }
    }
}

impl ApplyTypeAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: Box<dyn GraphTargetItem>,
        params: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            object,
            params,
        }
    }

    /// Java `hashCode()` (`79`-based over object and
    /// params; child hashes via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 3;
        hash = 79 * hash + objects_hash_code(Some(self.object.as_ref()));
        let params_hash: i32 = self.params.iter().fold(1, |acc, param| {
            31 * acc + objects_hash_code(Some(param.as_ref()))
        });
        hash = 79 * hash + params_hash;
        hash
    }
}

impl GraphTargetItem for ApplyTypeAvm2Item {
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
        for param in &self.params {
            visitor.visit(param.as_ref());
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let object_toks = self.object.tokens(local_data).into_as3();
        let params_toks: Vec<genco_lang_as3::Tokens> = self
            .params
            .iter()
            .map(|param| {
                if param
                    .as_ref()
                    .as_any()
                    .downcast_ref::<NullAvm2Item>()
                    .is_some()
                {
                    quote!(*)
                } else {
                    param.tokens(local_data).into_as3()
                }
            })
            .collect();
        let suffix: Option<genco_lang_as3::Tokens> = if self.params.is_empty() {
            None
        } else {
            Some(quote!(.<$(for param in params_toks join (,) => $param)>))
        };
        ItemTokens::As3(quote!($object_toks$suffix))
    }

    fn has_return_value(&self) -> bool {
        true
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
            .downcast_ref::<ApplyTypeAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object.as_ref(), other_item.object.as_ref())
                    && self.params.len() == other_item.params.len()
                    && self.params.iter().zip(other_item.params.iter()).all(
                        |(param, other_param)| {
                            objects_value_equals(param.as_ref(), other_param.as_ref())
                        },
                    )
            })
    }
}

impl Avm2Item for ApplyTypeAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for ApplyTypeAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
