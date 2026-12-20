// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.CommaExpressionItem`.

use genco::quote;
use std::any::Any;
use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_COMMA, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Comma expression item (Java `CommaExpressionItem`).
#[derive(Debug)]
pub struct CommaExpressionItem {
    base: TargetBase,
    /// Commands (Java `commands`).
    pub commands: Vec<Box<dyn GraphTargetItem>>,
}

impl Clone for CommaExpressionItem {
    fn clone(&self) -> Self {
        Self {
            base: self.base.clone(),
            commands: self.commands.iter().map(|item| item.clone_box()).collect(),
        }
    }
}

impl CommaExpressionItem {
    /// Constructs a comma expression (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        commands: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, PRECEDENCE_COMMA, None),
            commands,
        }
    }
}

impl SimpleValue for CommaExpressionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl CommaExpressionItem {
    fn tokens_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        local_data: &LocalData,
    ) -> genco::Tokens<L> {
        if self.commands.is_empty() {
            return genco::Tokens::<L>::new();
        }
        let inner = self.tokens_no_parenthesis_in::<L>(local_data);
        quote!(($inner))
    }

    fn tokens_no_parenthesis_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        local_data: &LocalData,
    ) -> genco::Tokens<L> {
        let parts: Vec<genco::Tokens<L>> = self
            .commands
            .iter()
            .filter(|command| !command.is_empty())
            .map(|command| {
                let base = command.tokens(local_data).into_lang::<L>();
                let comment = command.base().comment.clone();
                if comment.is_empty() {
                    base
                } else {
                    quote!($base$(genco::tokens::static_literal("/*"))$(comment)$(genco::tokens::static_literal("*/")))
                }
            })
            .collect();
        quote!($(for part in parts join (,) => $part))
    }
}

impl GraphTargetItem for CommaExpressionItem {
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

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit_all(&self.commands);
    }

    fn tokens_no_parenthesis(&self, local_data: &LocalData) -> ItemTokens {
        crate::graph::item_tokens::shared_dispatch(
            crate::graph::item_tokens::shared_is_as3(self.base().dialect.as_deref(), local_data),
            || self.tokens_no_parenthesis_in::<genco_lang_as3::As3>(local_data),
            || self.tokens_no_parenthesis_in::<genco_lang_as2::As2>(local_data),
        )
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
        self.commands
            .last()
            .map_or_else(TypeItem::unbounded_boxed, |last| last.return_type())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }
}
