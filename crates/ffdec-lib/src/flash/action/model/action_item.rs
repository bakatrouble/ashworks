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
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        precedence: i32,
    ) -> Self {
        Self::with_value(instruction, line_start_ins, precedence, None)
    }

    /// Constructs with a wrapped value (Java
    /// `(instruction, lineStartIns, precedence, value)`
    /// constructor).
    #[must_use]
    pub fn with_value(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        precedence: i32,
        value: Option<crate::graph::item_arena::ItemId>,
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
pub fn is_empty_string<T: GraphTargetItem + ?Sized>(target: &T) -> bool {
    match target.as_any().downcast_ref::<DirectValueActionItem>() {
        Some(item) => matches!(&item.value, PushValue::Str(value) if value.is_empty()),
        None => false,
    }
}

/// AS2 reserved words (Java `reservedWordsAS2`
/// in `IdentifiersDeobfuscation`, :152-181;
/// `super`/`this` are commented out upstream and
/// stay allowed here). Table lives in the
/// IdentifiersDeobfuscation port (6e-93).
pub use crate::flash::identifiers_deobfuscation::RESERVED_WORDS_AS2;

/// Identifier printing (Java
/// `IdentifiersDeobfuscation.printIdentifier` with
/// AS2 dialect): the port `LocalData` carries no
/// SWF reference, so the SWF is `None` and the
/// used-deobfuscations tracking set is a scratch
/// set (documented in the TypeItem port; the
/// replacements comment it feeds is a no-op at
/// shipped defaults).
#[must_use]
pub fn print_identifier(name: &str) -> String {
    let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
    crate::flash::identifiers_deobfuscation::print::print_identifier(
        None,
        &mut used,
        false,
        name,
        &[],
    )
}

/// Name validity (Java
/// `IdentifiersDeobfuscation.isValidName(false, ...)`,
/// IdentifiersDeobfuscation.java:546): delegated
/// to the ported check (6e-93).
#[must_use]
pub fn is_valid_name(name: &str, exceptions: &[&str]) -> bool {
    crate::flash::identifiers_deobfuscation::valid::is_valid_name(false, name, exceptions)
}

/// Appends the target without string quotes where Java
/// does (Java `ActionItem.stripQuotes`): direct string
/// and constant values print unquoted, everything else
/// delegates to the item's own `appendTo`.
/// Appends without quotes (Java `appendToNoQuotes`:
/// the default delegates to `appendTo`;
/// `DirectValueActionItem` overrides it).
pub fn append_no_quotes_tokens<T: GraphTargetItem + ?Sized>(
    target: &T,
    local_data: &LocalData,
) -> crate::graph::item_tokens::ItemTokens {
    match target.as_any().downcast_ref::<DirectValueActionItem>() {
        Some(item) => item.tokens_no_quotes(local_data),
        None => target.tokens(local_data),
    }
}

/// Unquoted string form (Java `toStringNoQuotes`).
#[must_use]
pub fn to_string_no_quotes_text<T: GraphTargetItem + ?Sized>(
    target: &T,
    local_data: &LocalData,
) -> String {
    append_no_quotes_tokens(target, local_data).render_as2()
}

/// Appends with a trailing newline when the item
/// needs one (Java `toStringNL`).
#[must_use]
pub fn append_nl_tokens(
    target_id: crate::graph::item_arena::ItemId,
    local_data: &LocalData,
) -> crate::graph::item_tokens::ItemTokens {
    let tokens = crate::graph::item_arena::with_item(target_id, |target| {
        target.tokens_try_with(target_id, local_data, "", false)
    })
    .unwrap_or_default();
    let needs_new_line =
        crate::graph::item_arena::with_item(target_id, |target| target.needs_new_line())
            .unwrap_or_default();
    if !needs_new_line {
        return tokens;
    }
    // Trailing newline is dynamic (needs_new_line gate).
    match tokens {
        crate::graph::item_tokens::ItemTokens::As3(text) => {
            crate::graph::item_tokens::ItemTokens::As3(format!("{text}\n"))
        }
        crate::graph::item_tokens::ItemTokens::As2(text) => {
            crate::graph::item_tokens::ItemTokens::As2(format!("{text}\n"))
        }
    }
}

/// Pairwise list equality (Java `List.equals` over
/// item `equals`).
#[must_use]
pub fn items_list_equals(
    a: &[crate::graph::item_arena::ItemId],
    b: &[crate::graph::item_arena::ItemId],
) -> bool {
    a.len() == b.len()
        && a.iter().zip(b.iter()).all(|(left, right)| {
            crate::graph::item_arena::with_item(*left, |l| {
                l.item_equals(&crate::graph::unit_arena::must_rc(*right))
            })
            .unwrap_or_default()
        })
}

/// Pairwise list value equality (Java
/// `objectsValueEquals` over lists).
#[must_use]
pub fn items_list_value_equals(
    a: &[crate::graph::item_arena::ItemId],
    b: &[crate::graph::item_arena::ItemId],
) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(left, right)| objects_value_equals(*left, *right))
}

pub fn strip_quotes_tokens<T: GraphTargetItem + ?Sized>(
    target: &T,
    local_data: &LocalData,
) -> crate::graph::item_tokens::ItemTokens {
    if let Some(item) = target.as_any().downcast_ref::<DirectValueActionItem>()
        && item.is_string()
    {
        return crate::graph::item_tokens::ItemTokens::literal_as2(
            &item.get_as_string().unwrap_or_default(),
        );
    }
    target.tokens(local_data)
}

/// `name(arg, ...)` call template shared by the
/// macro-generated AS2 call items (macro bodies cannot
/// interpolate genco templates on stable, so the macro
/// delegates here with precomputed sub-token-trees).
#[must_use]
pub fn call_tokens(name: &str, args: &[String]) -> String {
    format!("{name}({})", args.join(","))
}

/// `name(arg, ...)` with a raw suffix appended after
/// the last argument (load-items method suffix).
#[must_use]
pub fn call_suffix_tokens(name: &str, args: &[String], suffix: &str) -> String {
    format!("{name}({}{suffix})", args.join(","))
}

/// `name("escaped")` call template (string items).
#[must_use]
pub fn quoted_call_tokens(name: &str, escaped: &str) -> String {
    format!("{name}(\"{escaped}\")")
}

/// Pre-increment/decrement template: the object
/// parenthesized when `wrap`, then the suffix.
#[must_use]
pub fn pre_op_tokens(object: &str, wrap: bool, suffix: &str) -> String {
    if wrap {
        format!("({object}){suffix}")
    } else {
        format!("{object}{suffix}")
    }
}

/// Post-increment/decrement template: object then suffix.
#[must_use]
pub fn post_op_tokens(object: &str, suffix: &str) -> String {
    format!("{object}{suffix}")
}
