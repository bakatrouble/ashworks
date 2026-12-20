// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.IntegerValueItem`.

use std::any::Any;

use genco::quote;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::integer_value_type_item::IntegerValueTypeItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Integer value item (Java `IntegerValueItem`).
#[derive(Debug, Clone)]
pub struct IntegerValueItem {
    base: TargetBase,
    int_value: i32,
}

impl IntegerValueItem {
    /// Constructs an integer value item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        value: i32,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, PRECEDENCE_PRIMARY, None),
            int_value: value,
        }
    }

    /// Java `hashCode()` (`83`-based over the value).
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        83 * 3 + self.int_value
    }
}

impl IntegerValueTypeItem for IntegerValueItem {
    fn int_value(&self) -> i32 {
        self.int_value
    }
}

impl SimpleValue for IntegerValueItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl IntegerValueItem {
    fn tokens_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        local_data: &LocalData,
    ) -> genco::Tokens<L> {
        let _ = local_data;
        // Single interpolation is the StaticLiteral ->
        // Tokens<L> conversion (no generic literal ctor).
        quote!($(self.int_value.to_string()))
    }
}

impl GraphTargetItem for IntegerValueItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }
    fn base(&self) -> &TargetBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }
    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        crate::graph::item_tokens::shared_dispatch(
            crate::graph::item_tokens::shared_is_as3(self.base().dialect.as_deref(), local_data),
            || self.tokens_in::<genco_lang_as3::As3>(local_data),
            || self.tokens_in::<genco_lang_as2::As2>(local_data),
        )
    }

    fn is_compile_time(&self) -> bool {
        true
    }
    fn get_result(&self) -> Option<EcmaValue> {
        // Java: (long) intValue — modeled as Number (ECMAScript).
        Some(EcmaValue::Number(f64::from(self.int_value)))
    }
    fn has_return_value(&self) -> bool {
        true
    }
    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }
    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }
    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<IntegerValueItem>() {
            Some(other_item) => self.int_value == other_item.int_value,
            None => false,
        }
    }
}

impl PartialEq for IntegerValueItem {
    fn eq(&self, other: &Self) -> bool {
        self.int_value == other.int_value
    }
}

impl Eq for IntegerValueItem {}

impl Hash for IntegerValueItem {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.hash_code().hash(state);
    }
}
