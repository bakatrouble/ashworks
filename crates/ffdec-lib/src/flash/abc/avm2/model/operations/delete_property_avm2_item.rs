// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.operations.DeletePropertyAVM2Item`
//! (`toSource` via parser/script property items deferred
//! with that slice; the property-only constructor's
//! missing property name prints the object alone where
//! Java would NPE in `formatProperty`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_UNARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::avm2_item::{Avm2ItemBase, format_property_tokens, objects_hash_code};

/// Delete-property item (Java `DeletePropertyAVM2Item`).
#[derive(Debug)]
pub struct DeletePropertyAvm2Item {
    avm2: Avm2ItemBase,
    /// Object (Java `object`).
    pub object: Box<dyn GraphTargetItem>,
    /// Property name (Java `propertyName`).
    pub property_name: Option<Box<dyn GraphTargetItem>>,
    /// Source line (Java `line`, property constructor).
    line: i32,
    /// Static flag (Java `isStatic`).
    pub is_static: bool,
}

impl Clone for DeletePropertyAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object.clone_box(),
            property_name: self.property_name.as_ref().map(|item| item.clone_box()),
            line: self.line,
            is_static: self.is_static,
        }
    }
}

impl DeletePropertyAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: Box<dyn GraphTargetItem>,
        property_name: Option<Box<dyn GraphTargetItem>>,
        is_static: bool,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_UNARY),
            object,
            property_name,
            line: 0,
            is_static,
        }
    }

    /// Constructs from a property item alone (Java
    /// property constructor).
    #[must_use]
    pub fn new_for_property(property: Box<dyn GraphTargetItem>, line: i32) -> Self {
        Self {
            avm2: Avm2ItemBase::new(None, None, PRECEDENCE_UNARY),
            object: property,
            property_name: None,
            line,
            is_static: false,
        }
    }

    /// Source line (Java `line`).
    #[must_use]
    pub fn line(&self) -> i32 {
        self.line
    }

    /// Java `hashCode()` (`53`-based over object and
    /// property name; child hashes via
    /// `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 3;
        hash = 53 * hash + objects_hash_code(Some(self.object.as_ref()));
        hash = 53 * hash + objects_hash_code(self.property_name.as_deref());
        hash
    }
}

impl GraphTargetItem for DeletePropertyAvm2Item {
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
        if let Some(property_name) = &self.property_name {
            visitor.visit(property_name.as_ref());
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as3::Tokens::new();
        out.append("delete ");
        match &self.property_name {
            Some(property_name) => out.append(
                format_property_tokens(
                    self.object.as_ref(),
                    property_name.as_ref(),
                    local_data,
                    self.is_static,
                    false,
                )
                .into_as3(),
            ),
            None => out.append(self.object.tokens(local_data).into_as3()),
        }
        ItemTokens::As3(out)
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        Box::new(TypeItem::boolean())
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
            .downcast_ref::<DeletePropertyAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object.as_ref(), other_item.object.as_ref())
                    && match (&self.property_name, &other_item.property_name) {
                        (None, None) => true,
                        (Some(a), Some(b)) => objects_value_equals(a.as_ref(), b.as_ref()),
                        _ => false,
                    }
            })
    }
}

impl crate::flash::abc::avm2::model::avm2_item::Avm2Item for DeletePropertyAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for DeletePropertyAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
