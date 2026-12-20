// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.NameValuePair`
//! (the `ConvertAVM2Item` name-unwrap branch is deferred
//! with that item).

use genco::quote;
use std::any::Any;

use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::graph::graph_target_item::{
    GraphTargetItem, NOPRECEDENCE, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};
use super::double_value_avm2_item::DoubleValueAvm2Item;
use super::integer_value_avm2_item::IntegerValueAvm2Item;
use super::string_avm2_item::StringAvm2Item;

/// Name-value pair for object literals (Java
/// `NameValuePair`).
#[derive(Debug)]
pub struct NameValuePair {
    avm2: Avm2ItemBase,
    /// Name (Java `name`).
    pub name: Box<dyn GraphTargetItem>,
}

impl Clone for NameValuePair {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            name: self.name.clone_box(),
        }
    }
}

impl NameValuePair {
    /// Constructs the pair (Java constructor: source and
    /// line-start taken from the name item, value stored
    /// in the base `value` field). The typed instruction
    /// views stay `None`: Java recovers them by
    /// `instanceof` cast on the source item, which the
    /// port `Rc<dyn GraphSourceItem>` cannot express;
    /// the source references themselves are preserved.
    #[must_use]
    pub fn new(name: Box<dyn GraphTargetItem>, value: Option<Box<dyn GraphTargetItem>>) -> Self {
        let src = name.base().src.clone();
        let line_start = name.base().line_start_item.clone();
        Self {
            avm2: Avm2ItemBase {
                base: TargetBase::new(
                    Some(Avm2GraphTargetDialect::instance()),
                    src,
                    line_start,
                    NOPRECEDENCE,
                    value.map(std::rc::Rc::from),
                ),
                instruction: None,
                line_start_ins: None,
            },
            name,
        }
    }

    /// The pair value (Java base `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<&dyn GraphTargetItem> {
        self.avm2.base.value.as_deref()
    }

    /// Java `hashCode()` (`73`-based over the name;
    /// child hash via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        73 * 7 + objects_hash_code(Some(self.name.as_ref()))
    }
}

impl GraphTargetItem for NameValuePair {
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
        visitor.visit(self.name.as_ref());
        if let Some(value) = self.get_value() {
            visitor.visit(value);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let not_coerced = self.name.get_not_coerced();
        let needs_parents = not_coerced
            .as_ref()
            .as_any()
            .downcast_ref::<StringAvm2Item>()
            .is_none()
            && !is_number_value(not_coerced.as_ref());
        // Java NameValuePair.appendTo (:63-66): a
        // ConvertAVM2Item name typed STRING unwraps to
        // its inner value before printing.
        let unwrapped = self
            .name
            .as_any()
            .downcast_ref::<super::convert_avm2_item::ConvertAvm2Item>()
            .filter(|convert| {
                convert
                    .type_item
                    .as_any()
                    .downcast_ref::<crate::graph::type_item::TypeItem>()
                    .is_some_and(|type_item| {
                        type_item.type_eq(&crate::graph::type_item::TypeItem::string())
                    })
            })
            .and_then(|convert| convert.get_value());
        let name_toks: genco_lang_as3::Tokens = match unwrapped {
            Some(inner) => inner.tokens(local_data).into_as3(),
            None => self.name.tokens(local_data).into_as3(),
        };
        let name_toks: genco_lang_as3::Tokens = if needs_parents {
            quote!(($name_toks))
        } else {
            name_toks
        };
        let value_toks: genco_lang_as3::Tokens = match self.get_value() {
            Some(value) if value.as_any().downcast_ref::<TernarOpItem>().is_some() => {
                let value_toks = value.tokens(local_data).into_as3();
                quote!(($value_toks))
            }
            Some(value) => value.tokens(local_data).into_as3(),
            None => genco_lang_as3::Tokens::new(),
        };
        ItemTokens::As3(quote!($name_toks:$value_toks))
    }

    fn has_side_effect(&self) -> bool {
        self.name.has_side_effect()
            || self
                .get_value()
                .is_some_and(crate::graph::graph_target_item::GraphTargetItem::has_side_effect)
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
            .downcast_ref::<NameValuePair>()
            .is_some_and(|other_item| {
                objects_value_equals(self.name.as_ref(), other_item.name.as_ref())
                    && match (self.get_value(), other_item.get_value()) {
                        (None, None) => true,
                        (Some(a), Some(b)) => objects_value_equals(a, b),
                        _ => false,
                    }
            })
    }
}

impl Avm2Item for NameValuePair {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for NameValuePair {
    fn is_simple_value(&self) -> bool {
        false
    }
}

/// Whether the item is a numeric value item (Java
/// `instanceof NumberValueAVM2Item`): the ported
/// numeric value items are the downcast targets (the
/// marker trait itself is not `Any`-downcastable).
fn is_number_value(item: &dyn GraphTargetItem) -> bool {
    let any = item.as_any();
    any.downcast_ref::<IntegerValueAvm2Item>().is_some()
        || any.downcast_ref::<DoubleValueAvm2Item>().is_some()
}
