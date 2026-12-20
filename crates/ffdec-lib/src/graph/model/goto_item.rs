// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.GotoItem`
//! (implements `Block` with direct-children collectors, as in
//! Java).

use genco::quote;
use std::any::Any;
use std::rc::Rc;

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Goto item (Java `GotoItem`).
#[derive(Debug)]
pub struct GotoItem {
    base: TargetBase,
    /// Label name (Java `labelName`).
    pub label_name: Option<String>,
    /// Target commands (Java `targetCommands`, null until set).
    pub target_commands: Option<Vec<Box<dyn GraphTargetItem>>>,
}

impl Clone for GotoItem {
    fn clone(&self) -> Self {
        Self {
            base: self.base.clone(),
            label_name: self.label_name.clone(),
            target_commands: self
                .target_commands
                .as_ref()
                .map(|commands| commands.iter().map(|item| item.clone_box()).collect()),
        }
    }
}

impl GotoItem {
    /// Constructs a goto item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        label_name: Option<String>,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, PRECEDENCE_PRIMARY, None),
            label_name,
            target_commands: None,
        }
    }
}

impl SimpleValue for GotoItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl Block for GotoItem {
    fn get_continues(&self) -> Vec<ContinueItem> {
        // Java: direct children only (no recursion).
        self.target_commands
            .as_ref()
            .map_or_else(Vec::new, |commands| collect_continues(commands))
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        self.target_commands
            .as_ref()
            .map_or_else(Vec::new, |commands| collect_breaks(commands))
    }

    fn get_subs(&self) -> Vec<Vec<Box<dyn GraphTargetItem>>> {
        match &self.target_commands {
            Some(commands) => vec![commands.iter().map(|c| c.clone_box()).collect()],
            None => Vec::new(),
        }
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<Box<dyn GraphTargetItem>>> {
        match &mut self.target_commands {
            Some(commands) => vec![commands],
            None => Vec::new(),
        }
    }

    fn get_subs_ref(&self) -> Vec<&Vec<Box<dyn GraphTargetItem>>> {
        match &self.target_commands {
            Some(commands) => vec![commands],
            None => Vec::new(),
        }
    }
}

impl GotoItem {
    fn tokens_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        local_data: &LocalData,
    ) -> genco::Tokens<L> {
        if let Some(commands) = &self.target_commands {
            let label_toks: Option<genco::Tokens<L>> = self
                .label_name
                .as_ref()
                .map(|label| quote!($(label):$['\r']));
            let cmds =
                crate::graph::graph_target_item::commands_tokens(local_data, commands, false)
                    .into_lang::<L>();
            quote!($label_toks $cmds)
        } else {
            let label = self.label_name.as_deref().unwrap_or("");
            quote!($(genco::tokens::static_literal("§§goto("))$(label)$(genco::tokens::static_literal(")")))
        }
    }
}

impl GraphTargetItem for GotoItem {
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
        if let Some(commands) = &self.target_commands {
            visitor.visit_all(commands);
        }
    }

    fn visit_children_no_block(&self, _visitor: &mut dyn GraphTargetVisitorInterface) {
        // Java visitNoBlock: empty.
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        crate::graph::item_tokens::shared_dispatch(
            crate::graph::item_tokens::shared_is_as3(self.base().dialect.as_deref(), local_data),
            || self.tokens_in::<genco_lang_as3::As3>(local_data),
            || self.tokens_in::<genco_lang_as2::As2>(local_data),
        )
    }

    fn needs_semicolon(&self) -> bool {
        self.target_commands.is_none()
    }

    fn needs_new_line(&self) -> bool {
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
