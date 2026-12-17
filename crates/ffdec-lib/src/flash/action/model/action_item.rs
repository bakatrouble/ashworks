// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.action.model.ActionItem`:
//! the abstract AS2 item base. Java inheritance maps to
//! the established port pattern: concrete items embed
//! [`ActionItemBase`] and implement the [`ActionItem`]
//! trait (dialect is always the action dialect
//! singleton, Java `ActionGraphTargetDialect.INSTANCE`).
//!
//! Documented deviations:
//! - `toSourceCall` (AS2 source generation) is deferred
//!   with the `ActionSourceGenerator` slice.
//! - `strip_quotes` returns the writer (Java returns
//!   the writer too); the register-name printing keeps
//!   the documented `IdentifiersDeobfuscation` identity
//!   stand-in via `RegisterNumber::translate`.

use std::rc::Rc;

use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::model::local_data::LocalData;

use super::super::action_graph_target_dialect::ActionGraphTargetDialect;
use super::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::swf4::push::PushValue;

/// Shared AS2 item state (Java `ActionItem` superclass
/// fields via the `GraphTargetItem` constructors).
#[derive(Debug, Clone)]
pub struct ActionItemBase {
    /// Target base (Java superclass fields).
    pub base: TargetBase,
}

impl ActionItemBase {
    /// Constructs from instruction + line-start
    /// instruction at `NOPRECEDENCE` (Java `()`
    /// constructor shape via the shared base).
    #[must_use]
    pub fn new() -> Self {
        Self::with_value(None, None, NOPRECEDENCE, None)
    }

    /// Constructs with an explicit precedence (Java
    /// `(instruction, lineStartIns, precedence)`
    /// constructor).
    #[must_use]
    pub fn with_precedence(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        precedence: i32,
    ) -> Self {
        Self::with_value(instruction, line_start_ins, precedence, None)
    }

    /// Constructs with a wrapped value (Java
    /// `(instruction, lineStartIns, precedence, value)`
    /// constructor).
    #[must_use]
    pub fn with_value(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        precedence: i32,
        value: Option<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            base: TargetBase::new(
                Some(ActionGraphTargetDialect::instance()),
                instruction,
                line_start_ins,
                precedence,
                value,
            ),
        }
    }
}

impl Default for ActionItemBase {
    fn default() -> Self {
        Self::new()
    }
}

/// AS2 item interface (Java `ActionItem`).
pub trait ActionItem: GraphTargetItem {
    /// Shared AS2 base state.
    fn action_item_base(&self) -> &ActionItemBase;

    /// Mutable shared AS2 base state.
    fn action_item_base_mut(&mut self) -> &mut ActionItemBase;
}

/// Whether the target is the empty string (Java
/// `ActionItem.isEmptyString`).
#[must_use]
pub fn is_empty_string(target: &dyn GraphTargetItem) -> bool {
    match target.as_any().downcast_ref::<DirectValueActionItem>() {
        Some(item) => matches!(&item.value, PushValue::Str(value) if value.is_empty()),
        None => false,
    }
}

/// Appends the target without string quotes where Java
/// does (Java `ActionItem.stripQuotes`): direct string
/// and constant values print unquoted, everything else
/// delegates to the item's own `appendTo`.
pub fn strip_quotes(
    target: &dyn GraphTargetItem,
    local_data: &LocalData,
    writer: &mut GraphTextWriter,
) {
    if let Some(item) = target.as_any().downcast_ref::<DirectValueActionItem>()
        && item.is_string()
    {
        writer.append(&item.get_as_string().unwrap_or_default());
        return;
    }
    target.append_to(writer, local_data);
}
