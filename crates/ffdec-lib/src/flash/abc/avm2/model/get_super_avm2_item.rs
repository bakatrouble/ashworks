// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.GetSuperAVM2Item`
//! (no `toSource` in Java; the Java `object.toString()`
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
use super::full_multiname_avm2_item::FullMultinameAvm2Item;

/// Get-super item (Java `GetSuperAVM2Item`).
#[derive(Debug)]
pub struct GetSuperAvm2Item {
    avm2: Avm2ItemBase,
    /// Object (Java `object`).
    pub object: Box<dyn GraphTargetItem>,
    /// Property name (Java `propertyName`, typed
    /// `FullMultinameAVM2Item` in Java).
    pub property_name: Box<FullMultinameAvm2Item>,
    /// Declared type (Java `type`).
    pub type_item: Option<Box<dyn GraphTargetItem>>,
    /// Call type (Java `callType`).
    pub call_type: Option<Box<dyn GraphTargetItem>>,
    /// Static flag (Java `isStatic`).
    pub is_static: bool,
}

impl Clone for GetSuperAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object.clone_box(),
            property_name: self.property_name.clone(),
            type_item: self.type_item.as_ref().map(|item| item.clone_box()),
            call_type: self.call_type.as_ref().map(|item| item.clone_box()),
            is_static: self.is_static,
        }
    }
}

impl GetSuperAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: Box<dyn GraphTargetItem>,
        property_name: Box<FullMultinameAvm2Item>,
        type_item: Option<Box<dyn GraphTargetItem>>,
        call_type: Option<Box<dyn GraphTargetItem>>,
        is_static: bool,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            object,
            property_name,
            type_item,
            call_type,
            is_static,
        }
    }

    /// Java `hashCode()` (`29`-based over object and
    /// property name; child hashes via
    /// `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 3;
        hash = 29 * hash + objects_hash_code(Some(self.object.as_ref()));
        hash = 29 * hash + objects_hash_code(Some(self.property_name.as_ref()));
        hash
    }
}

impl GraphTargetItem for GetSuperAvm2Item {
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
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let property_toks = self.property_name.tokens(local_data).into_as3();
        let head: genco_lang_as3::Tokens = if render_item_empty(self.object.as_ref()) != "this"
            && self
                .object
                .get_through_duplicate()
                .as_ref()
                .as_any()
                .downcast_ref::<FindPropertyAvm2Item>()
                .is_none()
        {
            let object_toks = self.object.tokens(local_data).into_as3();
            quote!($object_toks.super.$property_toks)
        } else {
            quote!(super.$property_toks)
        };
        ItemTokens::As3(quote!($head))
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
            .downcast_ref::<GetSuperAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object.as_ref(), other_item.object.as_ref())
                    && objects_value_equals(
                        self.property_name.as_ref(),
                        other_item.property_name.as_ref(),
                    )
            })
    }
}

impl Avm2Item for GetSuperAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for GetSuperAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
