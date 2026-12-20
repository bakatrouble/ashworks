// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.PushItem`: push item
//! on the stack. The pushed value lives in `TargetBase.value`
//! (Java `super(..., value)`), with dialect/src/precedence copied
//! from it (Java constructor).

use genco::quote;
use std::any::Any;

use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Push item (Java `PushItem`).
#[derive(Debug, Clone)]
pub struct PushItem {
    base: TargetBase,
    /// As comment (Java `asComment`).
    pub as_comment: bool,
    /// Comment text (Java `comment`).
    pub comment: Option<String>,
}

impl PushItem {
    /// Constructs a push item over `value` (Java constructor).
    #[must_use]
    pub fn new(value: Box<dyn GraphTargetItem>) -> Self {
        let mut base = value.base().clone_without_value();
        base.value = Some(std::rc::Rc::from(value));
        Self {
            base,
            as_comment: false,
            comment: None,
        }
    }

    /// The pushed value (Java `value` field).
    #[must_use]
    pub fn value(&self) -> Option<&dyn GraphTargetItem> {
        self.base.value.as_deref()
    }
}

impl SimpleValue for PushItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl PushItem {
    fn tokens_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        local_data: &LocalData,
    ) -> genco::Tokens<L> {
        // Java: value.appendTry(localData) in both branches.
        let value_toks: Option<genco::Tokens<L>> = self.value().map(|value| {
            value
                .tokens_try_with(local_data, "", false)
                .into_lang::<L>()
        });
        if self.as_comment {
            value_toks.unwrap_or_default()
        } else {
            quote!($(genco::tokens::static_literal("§§push("))$value_toks$(genco::tokens::static_literal(")")))
        }
    }
}

impl GraphTargetItem for PushItem {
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

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn get_not_coerced(&self) -> Box<dyn GraphTargetItem> {
        self.value()
            .map_or_else(|| self.clone_box(), |v| v.get_not_coerced())
    }

    fn get_not_coerced_no_dup(&self) -> Box<dyn GraphTargetItem> {
        self.value()
            .map_or_else(|| self.clone_box(), |v| v.get_not_coerced_no_dup())
    }

    fn get_through_register(&self) -> Box<dyn GraphTargetItem> {
        self.value()
            .map_or_else(|| self.clone_box(), |v| v.get_through_register())
    }

    fn get_through_duplicate(&self) -> Box<dyn GraphTargetItem> {
        self.value()
            .map_or_else(|| self.clone_box(), |v| v.get_through_duplicate())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        // Java equals: value equality under Objects.equals.
        match other.as_any().downcast_ref::<PushItem>() {
            Some(other_push) => match (self.value(), other_push.value()) {
                (Some(a), Some(b)) => a.item_equals(b),
                (None, None) => true,
                _ => false,
            },
            None => false,
        }
    }
}

/// Java `hashCode()` = 3.
#[must_use]
pub fn java_hash_code() -> i32 {
    3
}
