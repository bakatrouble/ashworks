// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.UnboundedTypeItem`.
//!
//! Java extends `flash.abc.avm2.model.AVM2Item`; the AVM2Item
//! intermediate (identity for this item: `super(null, null,
//! NOPRECEDENCE)`) lands with the flash AVM2 slice, so this port
//! implements `GraphTargetItem` directly with the same state.

use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use genco::quote;

/// Unbounded type (`*`) (Java `UnboundedTypeItem`).
#[derive(Debug, Clone)]
pub struct UnboundedTypeItem {
    base: TargetBase,
}

impl UnboundedTypeItem {
    /// Constructs the unbounded type (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: TargetBase::new(None, None, None, NOPRECEDENCE, None),
        }
    }

    /// The unbounded type as a boxed target item (Java
    /// `TypeItem.UNBOUNDED`).
    #[must_use]
    pub fn boxed() -> Box<dyn GraphTargetItem> {
        Box::new(Self::new())
    }
}

impl Default for UnboundedTypeItem {
    fn default() -> Self {
        Self::new()
    }
}

impl SimpleValue for UnboundedTypeItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl UnboundedTypeItem {
    #[expect(
        clippy::unused_self,
        reason = "constant token tree; shared dispatch shape"
    )]
    fn tokens_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        local_data: &LocalData,
    ) -> genco::Tokens<L> {
        let _ = local_data;
        quote!(*)
    }
}

impl GraphTargetItem for UnboundedTypeItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn std::any::Any {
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
        self.clone_box()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }
}

impl std::fmt::Display for UnboundedTypeItem {
    /// Java `toString()` = `"*"`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("*")
    }
}
