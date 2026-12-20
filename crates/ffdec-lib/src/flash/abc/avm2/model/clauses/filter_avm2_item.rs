// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.clauses.FilterAVM2Item`
//! (`toSource` has no Java counterpart here; prints go
//! through the span funnel per Java `appendTo`,
//! FilterAVM2Item.java:65-70 (Boolean coerce
//! insertion itself landed in 6e-106).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use crate::flash::abc::avm2::model::avm2_item::{Avm2Item, Avm2ItemBase};

/// Filter item (Java `FilterAVM2Item`).
#[derive(Debug)]
pub struct FilterAvm2Item {
    avm2: Avm2ItemBase,
    /// Expression (Java `expression`).
    pub expression: Box<dyn GraphTargetItem>,
    /// Collection (Java `collection`).
    pub collection: Box<dyn GraphTargetItem>,
}

impl Clone for FilterAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            expression: self.expression.clone_box(),
            collection: self.collection.clone_box(),
        }
    }
}

impl FilterAvm2Item {
    /// Constructs the item (Java constructor, parameter
    /// order preserved).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        collection: Box<dyn GraphTargetItem>,
        expression: Box<dyn GraphTargetItem>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, NOPRECEDENCE),
            expression,
            collection,
        }
    }
}

impl GraphTargetItem for FilterAvm2Item {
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
        visitor.visit(self.expression.as_ref());
        visitor.visit(self.collection.as_ref());
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as3::Tokens::new();
        out.append(
            self.collection
                .tokens_try_with(local_data, "", false)
                .into_as3(),
        );
        out.append(".(");
        // Java FilterAVM2Item: expression.toString(.., "Boolean", true).
        out.append(
            self.expression
                .tokens_try_with(local_data, "Boolean", true)
                .into_as3(),
        );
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
            .downcast_ref::<FilterAvm2Item>()
            .is_some_and(|other_item| {
                crate::graph::graph_target_item::objects_value_equals(
                    self.expression.as_ref(),
                    other_item.expression.as_ref(),
                ) && crate::graph::graph_target_item::objects_value_equals(
                    self.collection.as_ref(),
                    other_item.collection.as_ref(),
                )
            })
    }
}

impl Avm2Item for FilterAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for FilterAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
