// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.ContinueItem`.
//! `label_required` mutation via `Cell<bool>` (see `BreakItem`).

use genco::quote;
use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Continue statement (Java `ContinueItem`).
#[derive(Debug, Clone)]
pub struct ContinueItem {
    base: TargetBase,
    /// Loop id (Java `loopId`).
    pub loop_id: i64,
    label_required: Cell<bool>,
}

impl ContinueItem {
    /// Constructs a continue item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        loop_id: i64,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, NOPRECEDENCE, None),
            loop_id,
            label_required: Cell::new(false),
        }
    }

    /// Whether a label is required (Java `labelRequired`).
    pub fn label_required(&self) -> bool {
        self.label_required.get()
    }
}

impl SimpleValue for ContinueItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl ContinueItem {
    fn tokens_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        _local_data: &LocalData,
    ) -> genco::Tokens<L> {
        quote!(continue$(if self.label_required.get() {
            $[' ']loop $(self.loop_id.to_string())
        }))
    }
}

impl GraphTargetItem for ContinueItem {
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
}
