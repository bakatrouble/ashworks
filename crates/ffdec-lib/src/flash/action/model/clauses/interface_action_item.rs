// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.clauses.InterfaceActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `startClass`/`endClass` writer
//! hooks dropped (no plain-core equivalents).

use genco::quote;
use std::any::Any;

use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::action_item::{ActionItem, ActionItemBase, append_no_quotes_tokens};
use super::without_global;

/// Interface clause (Java `InterfaceActionItem`).
#[derive(Debug)]
pub struct InterfaceActionItem {
    action_item: ActionItemBase,
    /// Interface name item (Java `name`).
    pub name: Box<dyn GraphTargetItem>,
    /// Super-interface items (Java `superInterfaces`).
    pub super_interfaces: Vec<Box<dyn GraphTargetItem>>,
}

impl Clone for InterfaceActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            name: self.name.clone_box(),
            super_interfaces: self
                .super_interfaces
                .iter()
                .map(|item| item.clone_box())
                .collect(),
        }
    }
}

impl InterfaceActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        name: Box<dyn GraphTargetItem>,
        super_interfaces: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(None, None, NOPRECEDENCE),
            name,
            super_interfaces,
        }
    }
}

impl GraphTargetItem for InterfaceActionItem {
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
        visitor.visit(self.name.as_ref());
        visitor.visit_all(&self.super_interfaces);
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let name_toks = append_no_quotes_tokens(self.name.as_ref(), local_data).into_as2();
        let extends_toks: Option<genco_lang_as2::Tokens> = if self.super_interfaces.is_empty() {
            None
        } else {
            let items_toks: Vec<genco_lang_as2::Tokens> = self
                .super_interfaces
                .iter()
                .map(|item| {
                    let stripped = without_global(item.as_ref());
                    append_no_quotes_tokens(stripped.as_ref(), local_data).into_as2()
                })
                .collect();
            Some(quote!($[' ']extends $(for item in &items_toks join (, ) => $item)))
        };
        ItemTokens::As2(quote! {
            interface $name_toks$extends_toks {
                $(ref toks { toks.indent(); }) $['\r']
                $(ref toks { toks.unindent(); }) $['\r']
            }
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

impl ActionItem for InterfaceActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for InterfaceActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
