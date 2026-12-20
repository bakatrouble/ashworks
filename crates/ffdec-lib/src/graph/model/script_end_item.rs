// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.ScriptEndItem`.

use std::any::Any;

use genco::quote;
use std::rc::Rc;

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::exit_item::ExitItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Script end item (Java `ScriptEndItem`).
#[derive(Debug, Clone)]
pub struct ScriptEndItem {
    base: TargetBase,
}

impl ScriptEndItem {
    /// Constructs a script end item (Java constructor).
    #[must_use]
    pub fn new(dialect: Option<Rc<dyn GraphTargetDialect>>) -> Self {
        Self {
            base: TargetBase::new(dialect, None, None, NOPRECEDENCE, None),
        }
    }
}

impl SimpleValue for ScriptEndItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl ExitItem for ScriptEndItem {}

impl ScriptEndItem {
    #[expect(
        clippy::unused_self,
        reason = "constant token tree; shared dispatch shape"
    )]
    fn tokens_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        local_data: &LocalData,
    ) -> genco::Tokens<L> {
        let _ = local_data;
        quote!(return;)
    }
}

impl GraphTargetItem for ScriptEndItem {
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

    fn needs_semicolon(&self) -> bool {
        false
    }

    fn is_empty(&self) -> bool {
        false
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
