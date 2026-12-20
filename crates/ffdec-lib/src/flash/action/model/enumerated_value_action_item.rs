// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.EnumeratedValueActionItem`
//! (the synthetic loop-variable placeholder pushed by
//! `ActionEnumerate`; `toSource` deferred with
//! `ActionSourceGenerator`).

use std::any::Any;

use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};

/// Enumerated value placeholder (Java
/// `EnumeratedValueActionItem`).
#[derive(Debug, Clone)]
pub struct EnumeratedValueActionItem {
    action_item: ActionItemBase,
}

impl EnumeratedValueActionItem {
    /// Constructs the item (Java constructor:
    /// `super(null, null, PRECEDENCE_PRIMARY)`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(None, None, PRECEDENCE_PRIMARY),
        }
    }
}

impl Default for EnumeratedValueActionItem {
    fn default() -> Self {
        Self::new()
    }
}

impl GraphTargetItem for EnumeratedValueActionItem {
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

    fn tokens(&self, _local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as2::Tokens::new();
        out.append("§§enumeration()");
        ItemTokens::As2(out)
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

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        other
            .as_any()
            .downcast_ref::<EnumeratedValueActionItem>()
            .is_some()
    }
}

impl ActionItem for EnumeratedValueActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for EnumeratedValueActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
