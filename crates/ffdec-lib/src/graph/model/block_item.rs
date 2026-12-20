// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.BlockItem`.
//!
//! Java prints commands via `Graph.graphToString`; that static
//! lands with the `Graph` slice — here `append_commands` with
//! `prev_line_item = None`, `as_block = false` (the same call
//! `graphToString` makes) is used between `startBlock`/`endBlock`.

use genco::quote;
use std::any::Any;
use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Block item (Java `BlockItem`).
#[derive(Debug)]
pub struct BlockItem {
    base: TargetBase,
    /// Commands (Java `commands`, package-private in Java).
    pub commands: Vec<Box<dyn GraphTargetItem>>,
}

impl Clone for BlockItem {
    fn clone(&self) -> Self {
        Self {
            base: self.base.clone(),
            commands: self.commands.iter().map(|item| item.clone_box()).collect(),
        }
    }
}

impl BlockItem {
    /// Constructs a block item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        commands: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, PRECEDENCE_PRIMARY, None),
            commands,
        }
    }
}

impl SimpleValue for BlockItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl BlockItem {
    fn tokens_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        local_data: &LocalData,
    ) -> genco::Tokens<L> {
        let cmds =
            crate::graph::graph_target_item::commands_tokens(local_data, &self.commands, false)
                .into_lang::<L>();
        quote! {
            {
                $cmds
            }
        }
    }
}

impl GraphTargetItem for BlockItem {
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
