// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.ConstructPropAVM2Item`
//! (no `toSource` in Java; `spaceBeforeCallParenthesis`
//! / `allowWrapHere` dropped with the plain-core writer).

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

use super::avm2_item::{
    Avm2Item, Avm2ItemBase, format_property_tokens, get_definition_by_name_tokens,
    objects_hash_code,
};
use super::full_multiname_avm2_item::FullMultinameAvm2Item;

/// Construct-property item (Java `ConstructPropAVM2Item`).
#[derive(Debug)]
pub struct ConstructPropAvm2Item {
    avm2: Avm2ItemBase,
    /// Object (Java `object`).
    pub object: Box<dyn GraphTargetItem>,
    /// Property name (Java `propertyName`).
    pub property_name: Box<dyn GraphTargetItem>,
    /// Arguments (Java `args`).
    pub args: Vec<Box<dyn GraphTargetItem>>,
    /// Declared type (Java `type`).
    pub type_item: Option<Box<dyn GraphTargetItem>>,
    /// Static flag (Java `isStatic`).
    pub is_static: bool,
}

impl Clone for ConstructPropAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object.clone_box(),
            property_name: self.property_name.clone_box(),
            args: self.args.iter().map(|arg| arg.clone_box()).collect(),
            type_item: self.type_item.as_ref().map(|item| item.clone_box()),
            is_static: self.is_static,
        }
    }
}

impl ConstructPropAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: Box<dyn GraphTargetItem>,
        property_name: Box<dyn GraphTargetItem>,
        args: Vec<Box<dyn GraphTargetItem>>,
        type_item: Option<Box<dyn GraphTargetItem>>,
        is_static: bool,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            object,
            property_name,
            args,
            type_item,
            is_static,
        }
    }

    /// Java `hashCode()` (`67`-based over object,
    /// property name, args list hash; child hashes via
    /// `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 7;
        hash = 67 * hash + objects_hash_code(Some(self.object.as_ref()));
        hash = 67 * hash + objects_hash_code(Some(self.property_name.as_ref()));
        let args_hash: i32 = self.args.iter().fold(1, |acc, arg| {
            31 * acc + objects_hash_code(Some(arg.as_ref()))
        });
        hash = 67 * hash + args_hash;
        hash
    }
}

impl GraphTargetItem for ConstructPropAvm2Item {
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
        visitor.visit(self.property_name.as_ref());
        for arg in &self.args {
            visitor.visit(arg.as_ref());
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as3::Tokens::new();
        out.append("new ");
        let mut is_get_definition = false;
        if let Some(fm) = self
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
            out.append(
                format_property_tokens(
                    self.object.as_ref(),
                    self.property_name.as_ref(),
                    local_data,
                    self.is_static,
                    false,
                )
                .into_as3(),
            );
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
            .downcast_ref::<ConstructPropAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object.as_ref(), other_item.object.as_ref())
                    && objects_value_equals(
                        self.property_name.as_ref(),
                        other_item.property_name.as_ref(),
                    )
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

impl Avm2Item for ConstructPropAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for ConstructPropAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
