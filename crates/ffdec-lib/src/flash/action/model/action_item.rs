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
use crate::graph::graph_target_item::{
    GraphTargetItem, NOPRECEDENCE, TargetBase, objects_value_equals,
};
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

/// AS2 reserved words (Java `reservedWordsAS2` in
/// `IdentifiersDeobfuscation`; `super`/`this` are
/// commented out upstream and stay allowed here).
pub const RESERVED_WORDS_AS2: &[&str] = &[
    "and",
    "break",
    "case",
    "catch",
    "class",
    "continue",
    "default",
    "delete",
    "do",
    "dynamic",
    "each",
    "else",
    "eq",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "ge",
    "get",
    "gt",
    "if",
    "ifFrameLoaded",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "intrinsic",
    "le",
    "ne",
    "new",
    "not",
    "null",
    "on",
    "onClipEvent",
    "or",
    "private",
    "public",
    "return",
    "set",
    "static",
    "switch",
    "tellTarget",
    "throw",
    "true",
    "try",
    "typeof",
    "undefined",
    "var",
    "void",
    "while",
    "with",
];

/// Identifier printing stand-in (Java
/// `IdentifiersDeobfuscation.printIdentifier`): identity,
/// as in the AVM2 `localRegName` stand-in, until the
/// `IdentifiersDeobfuscation` port lands.
#[must_use]
pub fn print_identifier(name: &str) -> String {
    name.to_string()
}

/// Name validity stand-in (Java
/// `IdentifiersDeobfuscation.isValidName(false, ...)`):
/// exception names always pass, AS2 reserved words
/// fail, then the `VALID_NAME_PATTERN` shape
/// (`^[a-zA-Z_$][a-zA-Z0-9_$]*$`) or a Unicode
/// identifier shape (alphabetic start, alphanumeric
/// continue — the Java `IDENTIFIER_PATTERN` classes
/// are Unicode ranges, approximated here).
#[must_use]
pub fn is_valid_name(name: &str, exceptions: &[&str]) -> bool {
    if exceptions.contains(&name) {
        return true;
    }
    if RESERVED_WORDS_AS2.contains(&name) {
        return false;
    }
    let mut chars = name.chars();
    let valid_first = match chars.next() {
        Some(first) => {
            first.is_ascii_uppercase()
                || first.is_ascii_lowercase()
                || first == '_'
                || first == '$'
                || first.is_alphabetic()
        }
        None => false,
    };
    valid_first
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$' || c.is_alphanumeric())
}

/// Appends the target without string quotes where Java
/// does (Java `ActionItem.stripQuotes`): direct string
/// and constant values print unquoted, everything else
/// delegates to the item's own `appendTo`.
/// Appends without quotes (Java `appendToNoQuotes`:
/// the default delegates to `appendTo`;
/// `DirectValueActionItem` overrides it).
pub fn append_no_quotes(
    target: &dyn GraphTargetItem,
    local_data: &LocalData,
    writer: &mut GraphTextWriter,
) {
    match target.as_any().downcast_ref::<DirectValueActionItem>() {
        Some(item) => item.append_to_no_quotes(writer, local_data),
        None => target.append_to(writer, local_data),
    }
}

/// Unquoted string form (Java `toStringNoQuotes`).
#[must_use]
pub fn to_string_no_quotes_text(target: &dyn GraphTargetItem, local_data: &LocalData) -> String {
    let mut writer = GraphTextWriter::new();
    append_no_quotes(target, local_data, &mut writer);
    writer.as_str().to_string()
}

/// Appends with a trailing newline when the item
/// needs one (Java `toStringNL`).
pub fn append_nl(
    target: &dyn GraphTargetItem,
    local_data: &LocalData,
    writer: &mut GraphTextWriter,
) {
    target.append_try(writer, local_data);
    if target.needs_new_line() {
        writer.new_line();
    }
}

/// Pairwise list equality (Java `List.equals` over
/// item `equals`).
#[must_use]
pub fn items_list_equals(a: &[Box<dyn GraphTargetItem>], b: &[Box<dyn GraphTargetItem>]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(left, right)| left.item_equals(right.as_ref()))
}

/// Pairwise list value equality (Java
/// `objectsValueEquals` over lists).
#[must_use]
pub fn items_list_value_equals(
    a: &[Box<dyn GraphTargetItem>],
    b: &[Box<dyn GraphTargetItem>],
) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(left, right)| objects_value_equals(left.as_ref(), right.as_ref()))
}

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
