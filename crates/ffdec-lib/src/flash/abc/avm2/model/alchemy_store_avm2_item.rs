//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.AlchemyStoreAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};

/// Alchemy store item (Java `AlchemyStoreAVM2Item`).
#[derive(Debug)]
pub struct AlchemyStoreAvm2Item {
    avm2: Avm2ItemBase,
    /// Type name (Java `type`).
    pub type_name: String,
    /// Size (Java `size`).
    pub size: i32,
    /// Offset (Java `ofs`).
    pub ofs: Box<dyn GraphTargetItem>,
}

impl Clone for AlchemyStoreAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            type_name: self.type_name.clone(),
            size: self.size,
            ofs: self.ofs.clone_box(),
        }
    }
}

impl AlchemyStoreAvm2Item {
    /// Constructs the item (Java constructor; the value
    /// becomes the base `value`).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        value: Box<dyn GraphTargetItem>,
        ofs: Box<dyn GraphTargetItem>,
        type_name: String,
        size: i32,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new_with_value(
                instruction,
                line_start_ins,
                crate::graph::graph_target_item::PRECEDENCE_PRIMARY,
                Some(value),
            ),
            type_name,
            size,
            ofs,
        }
    }

    /// The stored value (Java base `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<&dyn GraphTargetItem> {
        self.avm2.base.value.as_deref()
    }

    /// Java `hashCode()` (`97`-based over type, size,
    /// offset).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 97 * 5 + super::string_avm2_item::java_string_hash(&self.type_name);
        hash = 97 * hash + self.size;
        hash = 97 * hash + super::avm2_item::objects_hash_code(Some(self.ofs.as_ref()));
        hash
    }
}

impl GraphTargetItem for AlchemyStoreAvm2Item {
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
        visitor.visit(self.ofs.as_ref());
        if let Some(value) = self.get_value() {
            visitor.visit(value);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as3::Tokens::new();
        let mut type_size = format!("{}{}", self.type_name, self.size);
        if self.type_name == "f4" {
            type_size = "f32x4".to_string();
        }
        out.append("s");
        out.append(&type_size);
        out.append("(");
        if let Some(value) = self.get_value() {
            out.append(value.tokens(local_data).into_as3());
        }
        out.append(",");
        out.append(self.ofs.tokens(local_data).into_as3());
        out.append(")");
        ItemTokens::As3(out)
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        other
            .as_any()
            .downcast_ref::<AlchemyStoreAvm2Item>()
            .is_some_and(|other_item| {
                other_item.size == self.size
                    && other_item.type_name == self.type_name
                    && crate::graph::graph_target_item::objects_value_equals(
                        self.ofs.as_ref(),
                        other_item.ofs.as_ref(),
                    )
                    && match (self.get_value(), other_item.get_value()) {
                        (None, None) => true,
                        (Some(a), Some(b)) => {
                            crate::graph::graph_target_item::objects_value_equals(a, b)
                        }
                        _ => false,
                    }
            })
    }
}

impl Avm2Item for AlchemyStoreAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for AlchemyStoreAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
