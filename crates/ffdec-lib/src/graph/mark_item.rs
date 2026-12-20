// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.MarkItem`: a marker item
//! printed as a `// decompiler mark:<mark>` comment.

use crate::flash::app_resources;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;
use genco::quote;

/// Special item for marking a position (Java `MarkItem`).
#[derive(Debug, Clone)]
pub struct MarkItem {
    base: TargetBase,
    mark: String,
}

impl MarkItem {
    /// Constructs a mark item (Java constructor).
    pub fn new(mark: impl Into<String>) -> Self {
        Self {
            base: TargetBase::new(None, None, None, NOPRECEDENCE, None),
            mark: mark.into(),
        }
    }

    /// The mark string (Java `getMark()`).
    #[must_use]
    pub fn get_mark(&self) -> &str {
        &self.mark
    }
}

impl SimpleValue for MarkItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl MarkItem {
    fn tokens_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        _local_data: &LocalData,
    ) -> genco::Tokens<L> {
        let translated = app_resources::translate("decompilerMark");
        quote!($(genco::tokens::static_literal("//")) $translated:$(&self.mark))
    }
}

impl GraphTargetItem for MarkItem {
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

    fn is_empty(&self) -> bool {
        true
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
}
