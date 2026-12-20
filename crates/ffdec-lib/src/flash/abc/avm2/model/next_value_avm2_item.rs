// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.NextValueAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! `spaceBeforeCallParenthesis` has no plain-core
//! writer equivalent and is dropped, as in prior items).

use genco::quote;
use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{
    GraphTargetItem, NOPRECEDENCE, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::format_property::same_item_object;
use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};

/// Next-value item (Java `NextValueAVM2Item`).
#[derive(Debug)]
pub struct NextValueAvm2Item {
    avm2: Avm2ItemBase,
    /// Index (Java `index`).
    pub index: Box<dyn GraphTargetItem>,
    /// Object (Java `obj`).
    pub obj: Box<dyn GraphTargetItem>,
    /// Local register holding the result, when assigned
    /// (Java `localReg`).
    pub local_reg: Option<Box<dyn GraphTargetItem>>,
}

impl Clone for NextValueAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            index: self.index.clone_box(),
            obj: self.obj.clone_box(),
            local_reg: self.local_reg.as_ref().map(|item| item.clone_box()),
        }
    }
}

impl NextValueAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        index: Box<dyn GraphTargetItem>,
        obj: Box<dyn GraphTargetItem>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, NOPRECEDENCE),
            index,
            obj,
            local_reg: None,
        }
    }

    /// Java `hashCode()` (`53`-based over index and obj;
    /// child hashes via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 5;
        hash = 53 * hash + objects_hash_code(Some(self.index.as_ref()));
        hash = 53 * hash + objects_hash_code(Some(self.obj.as_ref()));
        hash
    }
}

impl GraphTargetItem for NextValueAvm2Item {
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
        visitor.visit(self.index.as_ref());
        visitor.visit(self.obj.as_ref());
        if let Some(local_reg) = &self.local_reg
            && !same_item_object(local_reg.as_ref(), self.index.as_ref())
        {
            visitor.visit(local_reg.as_ref());
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        if let Some(local_reg) = &self.local_reg {
            let local_reg_toks = local_reg.tokens(local_data).into_as3();
            return ItemTokens::As3(quote!($local_reg_toks));
        }
        let index_toks = self.index.tokens(local_data).into_as3();
        let obj_toks = self.obj.tokens(local_data).into_as3();
        ItemTokens::As3(
            quote!($(genco::tokens::static_literal("§§nextvalue"))($index_toks,$obj_toks)),
        )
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
            .downcast_ref::<NextValueAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.index.as_ref(), other_item.index.as_ref())
                    && objects_value_equals(self.obj.as_ref(), other_item.obj.as_ref())
            })
    }
}

impl Avm2Item for NextValueAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for NextValueAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
