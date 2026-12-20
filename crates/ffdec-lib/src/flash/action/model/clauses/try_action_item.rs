// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.clauses.TryActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: writer formatting flags
//! dropped; catch scope shadowing runs on a cloned
//! `LocalData`; absent command lists print no block
//! (Java passes them to `appendBlock`).

use genco::quote;
use std::any::Any;

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::action_item::{
    ActionItem, ActionItemBase, append_no_quotes_tokens, is_valid_name, print_identifier,
    strip_quotes_tokens, to_string_no_quotes_text,
};

fn clone_list(list: &[Box<dyn GraphTargetItem>]) -> Vec<Box<dyn GraphTargetItem>> {
    list.iter().map(|item| item.clone_box()).collect()
}

/// Try/catch/finally clause (Java `TryActionItem`).
#[derive(Debug)]
pub struct TryActionItem {
    action_item: ActionItemBase,
    /// Try body (Java `tryCommands`).
    pub try_commands: Option<Vec<Box<dyn GraphTargetItem>>>,
    /// Catch parameter names (Java
    /// `catchExceptionNames`).
    pub catch_exception_names: Vec<Box<dyn GraphTargetItem>>,
    /// Catch parameter types (Java
    /// `catchExceptionTypes`).
    pub catch_exception_types: Vec<Option<Box<dyn GraphTargetItem>>>,
    /// Catch bodies (Java `catchCommands`).
    pub catch_commands: Vec<Vec<Box<dyn GraphTargetItem>>>,
    /// Finally body (Java `finallyCommands`).
    pub finally_commands: Option<Vec<Box<dyn GraphTargetItem>>>,
}

impl Clone for TryActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            try_commands: self.try_commands.as_ref().map(|list| clone_list(list)),
            catch_exception_names: clone_list(&self.catch_exception_names),
            catch_exception_types: self
                .catch_exception_types
                .iter()
                .map(|item| item.as_ref().map(|inner| inner.clone_box()))
                .collect(),
            catch_commands: self
                .catch_commands
                .iter()
                .map(|list| clone_list(list))
                .collect(),
            finally_commands: self.finally_commands.as_ref().map(|list| clone_list(list)),
        }
    }
}

impl TryActionItem {
    /// Default catch-parameter name (Java
    /// `DEFAULT_EXCEPTION_NAME`).
    pub const DEFAULT_EXCEPTION_NAME: &'static str = "_loc_e_";

    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        try_commands: Option<Vec<Box<dyn GraphTargetItem>>>,
        catch_exception_names: Vec<Box<dyn GraphTargetItem>>,
        catch_exception_types: Vec<Option<Box<dyn GraphTargetItem>>>,
        catch_commands: Vec<Vec<Box<dyn GraphTargetItem>>>,
        finally_commands: Option<Vec<Box<dyn GraphTargetItem>>>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(None, None, NOPRECEDENCE),
            try_commands,
            catch_exception_names,
            catch_exception_types,
            catch_commands,
            finally_commands,
        }
    }
}

impl GraphTargetItem for TryActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit_all(&self.catch_exception_names);
        for item in self.catch_exception_types.iter().flatten() {
            visitor.visit(item.as_ref());
        }
        if let Some(try_commands) = &self.try_commands {
            visitor.visit_all(try_commands);
        }
        for commands in &self.catch_commands {
            visitor.visit_all(commands);
        }
        if let Some(finally_commands) = &self.finally_commands {
            visitor.visit_all(finally_commands);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let try_toks: Option<genco_lang_as2::Tokens> =
            self.try_commands.as_ref().map(|try_commands| {
                crate::graph::graph_target_item::block_tokens(local_data, try_commands, None)
                    .into_as2()
            });
        let catch_toks: Vec<genco_lang_as2::Tokens> = (0..self.catch_exception_names.len())
            .map(|index| {
                let name_item = &self.catch_exception_names[index];
                let name_text = to_string_no_quotes_text(name_item.as_ref(), local_data);
                let name_toks: genco_lang_as2::Tokens = if name_text.is_empty() {
                    let text = Self::DEFAULT_EXCEPTION_NAME;
                    ItemTokens::literal_as2(text).into_as2()
                } else if !is_valid_name(&name_text, &[]) {
                    let text = print_identifier(&name_text);
                    ItemTokens::literal_as2(&text).into_as2()
                } else {
                    strip_quotes_tokens(name_item.as_ref(), local_data).into_as2()
                };
                let type_toks: Option<genco_lang_as2::Tokens> =
                    match self.catch_exception_types.get(index) {
                        Some(Some(exception_type)) => {
                            let type_toks_inner =
                                append_no_quotes_tokens(exception_type.as_ref(), local_data)
                                    .into_as2();
                            Some(quote!(:$type_toks_inner))
                        }
                        _ => None,
                    };
                let mut owned = local_data.clone();
                if let Some(scope) = &owned.as2_class_member_scope {
                    owned.as2_class_member_scope = Some(scope.with_shadowed_name(&name_text));
                }
                let body_toks: genco_lang_as2::Tokens = if let Some(commands) =
                    self.catch_commands.get(index)
                {
                    crate::graph::graph_target_item::block_tokens(&owned, commands, None).into_as2()
                } else {
                    genco_lang_as2::Tokens::new()
                };
                quote!(catch($name_toks$type_toks) $body_toks)
            })
            .collect();
        let finally_non_empty = self
            .finally_commands
            .as_ref()
            .is_some_and(|commands| !commands.is_empty());
        let finally_toks: Option<genco_lang_as2::Tokens> =
            if self.catch_exception_names.is_empty() || finally_non_empty {
                let body_toks: Option<genco_lang_as2::Tokens> =
                    self.finally_commands.as_ref().map(|finally_commands| {
                        crate::graph::graph_target_item::block_tokens(
                            local_data,
                            finally_commands,
                            None,
                        )
                        .into_as2()
                    });
                Some(quote!(finally $body_toks))
            } else {
                None
            };
        ItemTokens::As2(quote! {
            try$try_toks
            $(for catch in &catch_toks => $catch)
            $finally_toks
        })
    }

    fn needs_semicolon(&self) -> bool {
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

impl ActionItem for TryActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for TryActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl Block for TryActionItem {
    fn get_subs(&self) -> Vec<Vec<Box<dyn GraphTargetItem>>> {
        let mut ret: Vec<Vec<Box<dyn GraphTargetItem>>> = Vec::new();
        if let Some(try_commands) = &self.try_commands {
            ret.push(clone_list(try_commands));
        }
        for commands in &self.catch_commands {
            ret.push(clone_list(commands));
        }
        if let Some(finally_commands) = &self.finally_commands {
            ret.push(clone_list(finally_commands));
        }
        ret
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<Box<dyn GraphTargetItem>>> {
        // Java getSubs returns fresh lists for absent
        // bodies; the port exposes only present lists
        // (documented in the port map).
        let mut ret: Vec<&mut Vec<Box<dyn GraphTargetItem>>> = Vec::new();
        if let Some(try_commands) = &mut self.try_commands {
            ret.push(try_commands);
        }
        for commands in &mut self.catch_commands {
            ret.push(commands);
        }
        if let Some(finally_commands) = &mut self.finally_commands {
            ret.push(finally_commands);
        }
        ret
    }

    fn get_subs_ref(&self) -> Vec<&Vec<Box<dyn GraphTargetItem>>> {
        let mut ret: Vec<&Vec<Box<dyn GraphTargetItem>>> = Vec::new();
        if let Some(try_commands) = &self.try_commands {
            ret.push(try_commands);
        }
        for commands in &self.catch_commands {
            ret.push(commands);
        }
        if let Some(finally_commands) = &self.finally_commands {
            ret.push(finally_commands);
        }
        ret
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        let mut ret: Vec<ContinueItem> = Vec::new();
        if let Some(try_commands) = &self.try_commands {
            ret.extend(collect_continues(try_commands));
        }
        for commands in &self.catch_commands {
            ret.extend(collect_continues(commands));
        }
        if let Some(finally_commands) = &self.finally_commands {
            ret.extend(collect_continues(finally_commands));
        }
        ret
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        let mut ret: Vec<BreakItem> = Vec::new();
        if let Some(try_commands) = &self.try_commands {
            ret.extend(collect_breaks(try_commands));
        }
        for commands in &self.catch_commands {
            ret.extend(collect_breaks(commands));
        }
        if let Some(finally_commands) = &self.finally_commands {
            ret.extend(collect_breaks(finally_commands));
        }
        ret
    }
}
