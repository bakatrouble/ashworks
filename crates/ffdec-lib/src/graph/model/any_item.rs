// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.AnyItem`.

use std::any::Any;

use genco::quote;
use std::rc::Rc;

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Any item (Java `AnyItem`).
#[derive(Debug, Clone)]
pub struct AnyItem {
    base: TargetBase,
}

impl AnyItem {
    /// Constructs an any item (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: TargetBase::new(None, None, None, NOPRECEDENCE, None),
        }
    }
}

impl Default for AnyItem {
    fn default() -> Self {
        Self::new()
    }
}

impl SimpleValue for AnyItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl AnyItem {
    #[expect(
        clippy::unused_self,
        reason = "constant token tree; shared dispatch shape"
    )]
    fn tokens_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        local_data: &LocalData,
    ) -> genco::Tokens<L> {
        let _ = local_data;
        // Single interpolation is the StaticLiteral ->
        // Tokens<L> conversion (no generic literal ctor).
        quote!($(genco::tokens::static_literal("§§any()")))
    }
}

impl GraphTargetItem for AnyItem {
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
        true
    }
    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }
    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }
}

type _DialectParity = Rc<dyn GraphTargetDialect>;
