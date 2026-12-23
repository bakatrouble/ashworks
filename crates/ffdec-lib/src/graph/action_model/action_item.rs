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

use ash_ast::as2::ast::{
    Affix, BinaryOperator, Expr as As2Expr, ExprKind as As2ExprKind, UnaryOperator,
};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};
use ash_ast::as3::ast::UnOp;

use crate::graph::graph_target_item::{NOPRECEDENCE, TargetBase, objects_value_equals};
use crate::graph::item_enum::GraphItem;
use crate::graph::model::local_data::{RenderState, SharedContext};

use super::direct_value_action_item::DirectValueActionItem;
use crate::graph::action_model::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::graph::action_model::push_value::PushValue;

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
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        precedence: i32,
    ) -> Self {
        Self::with_value(instruction, line_start_ins, precedence, None)
    }

    /// Constructs with a wrapped value (Java
    /// `(instruction, lineStartIns, precedence, value)`
    /// constructor).
    #[must_use]
    pub fn with_value(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        precedence: i32,
        value: Option<ItemId>,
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
pub trait ActionItem {
    /// Shared AS2 base state.
    fn action_item_base(&self) -> &ActionItemBase;

    /// Mutable shared AS2 base state.
    fn action_item_base_mut(&mut self) -> &mut ActionItemBase;
}

/// Whether the target is the empty string (Java
/// `ActionItem.isEmptyString`).
#[must_use]
pub fn is_empty_string(target: &GraphItem) -> bool {
    match target.as_item::<DirectValueActionItem>() {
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
use crate::flash::identifiers_deobfuscation::print::print_identifier as print_print_identifier;
use crate::flash::identifiers_deobfuscation::valid::is_valid_name as valid_is_valid_name;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::unit_arena::must_rc;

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
    print_print_identifier(None, &mut used, false, name, &[])
}

/// Name validity (Java
/// `IdentifiersDeobfuscation.isValidName(false, ...)`,
/// IdentifiersDeobfuscation.java:546): delegated
/// to the ported check (6e-93).
#[must_use]
pub fn is_valid_name(name: &str, exceptions: &[&str]) -> bool {
    valid_is_valid_name(false, name, exceptions)
}

/// Appends the target without string quotes where Java
/// does (Java `ActionItem.stripQuotes`): direct string
/// and constant values print unquoted, everything else
/// delegates to the item's own `appendTo`.
/// Appends without quotes (Java `appendToNoQuotes`:
/// the default delegates to `appendTo`;
/// `DirectValueActionItem` overrides it).
#[must_use]
pub fn append_no_quotes_tokens(
    target: &GraphItem,
    shared: &SharedContext,
    state: &RenderState,
) -> ItemTokens {
    match target.as_item::<DirectValueActionItem>() {
        Some(item) => item.tokens_no_quotes(shared, state),
        None => target.tokens(shared, state),
    }
}

/// Unquoted string form (Java `toStringNoQuotes`).
#[must_use]
pub fn to_string_no_quotes(
    target: &GraphItem,
    shared: &SharedContext,
    state: &RenderState,
) -> String {
    append_no_quotes_tokens(target, shared, state).render_as2()
}

/// Appends with a trailing newline when the item
/// needs one (Java `toStringNL`).
#[must_use]
pub fn append_nl_tokens(
    target_id: ItemId,
    shared: &SharedContext,
    state: &RenderState,
) -> ItemTokens {
    let mut tokens = with_item(target_id, |target| {
        target.tokens_try_with(target_id, shared, state, "", false)
    })
    .unwrap_or_default();
    let needs_new_line = with_item(target_id, GraphItem::needs_new_line).unwrap_or_default();
    if !needs_new_line {
        return tokens;
    }
    // Trailing newline is dynamic (needs_new_line gate).
    tokens.append_suffix("\n");
    tokens
}

/// Pairwise list equality (Java `List.equals` over
/// item `equals`).
#[must_use]
pub fn items_list_equals(a: &[ItemId], b: &[ItemId]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b.iter()).all(|(left, right)| {
            with_item(*left, |l| l.item_equals(&must_rc(*right))).unwrap_or_default()
        })
}

/// Pairwise list value equality (Java
/// `objectsValueEquals` over lists).
#[must_use]
pub fn items_list_value_equals(a: &[ItemId], b: &[ItemId]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(left, right)| objects_value_equals(*left, *right))
}

#[must_use]
pub fn strip_quotes_tokens(
    target: &GraphItem,
    shared: &SharedContext,
    state: &RenderState,
) -> ItemTokens {
    if let Some(item) = target.as_item::<DirectValueActionItem>()
        && item.is_string()
    {
        return ItemTokens::as2_expr(ItemTokens::as2_parsed(
            &item.get_as_string().unwrap_or_default(),
        ));
    }
    target.tokens(shared, state)
}

/// `name(arg, ...)` call node shared by the
/// macro-generated AS2 call items (macro bodies cannot
/// interpolate genco templates on stable, so the macro
/// delegates here with precomputed sub-token-trees).
#[must_use]
pub fn call_expr(name: &str, args: &[String]) -> As2Expr {
    As2Spanned::new(
        As2Span::default(),
        As2ExprKind::Call {
            name: Box::new(ItemTokens::as2_parsed(name)),
            args: args.iter().map(|arg| ItemTokens::as2_parsed(arg)).collect(),
        },
    )
}

/// `name(arg, ...)` with a raw suffix appended after
/// the last argument (load-items method suffix).
#[must_use]
pub fn call_suffix_expr(name: &str, args: &[String], suffix: &str) -> As2Expr {
    let mut exprs: Vec<As2Expr> = args.iter().map(|arg| ItemTokens::as2_parsed(arg)).collect();
    if suffix.is_empty() {
        // No suffix: plain call.
    } else if let Some(last) = exprs.last_mut() {
        let mut toks = ItemTokens::as2_expr(last.clone());
        toks.append_suffix(suffix);
        *last = toks.expr_as2();
    } else {
        exprs.push(ItemTokens::as2_parsed(suffix));
    }
    As2Spanned::new(
        As2Span::default(),
        As2ExprKind::Call {
            name: Box::new(ItemTokens::as2_parsed(name)),
            args: exprs,
        },
    )
}

/// `name("escaped")` call node (string items).
#[must_use]
pub fn quoted_call_expr(name: &str, escaped: &str) -> As2Expr {
    As2Spanned::new(
        As2Span::default(),
        As2ExprKind::Call {
            name: Box::new(ItemTokens::as2_parsed(name)),
            args: vec![As2Expr::string(unescape_action_script_string(escaped))],
        },
    )
}

/// Inverse of `escape_action_script_string` (the
/// genco quoted-string escapes).
fn unescape_action_script_string(escaped: &str) -> String {
    let mut out = String::with_capacity(escaped.len());
    let mut chars = escaped.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('b') => out.push('\u{08}'),
            Some('f') => out.push('\u{0c}'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                if let Some(c) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(c);
                }
            }
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// Pre-increment/decrement node: the object
/// parenthesized when `wrap`, then the amount suffix
/// (` + 1` / ` - 1` amount forms; other suffixes ride
/// as appended placeholder text).
#[must_use]
pub fn pre_op_expr(object: &str, wrap: bool, suffix: &str) -> As2Expr {
    let operand = ItemTokens::as2_parsed(object);
    let operand = if wrap {
        As2Spanned::new(
            As2Span::default(),
            As2ExprKind::Parenthesis(Box::new(operand)),
        )
    } else {
        operand
    };
    let amount = || ItemTokens::as2_parsed("1");
    match suffix {
        " + 1" => As2Spanned::new(
            As2Span::default(),
            As2ExprKind::BinaryOperator(BinaryOperator::Add, Box::new(operand), Box::new(amount())),
        ),
        " - 1" => As2Spanned::new(
            As2Span::default(),
            As2ExprKind::BinaryOperator(BinaryOperator::Sub, Box::new(operand), Box::new(amount())),
        ),
        _ => {
            let mut toks = ItemTokens::as2_expr(operand);
            toks.append_suffix(suffix);
            toks.expr_as2()
        }
    }
}

/// Post-increment/decrement node: object then operator.
#[must_use]
pub fn post_op_expr(object: &str, op: UnOp) -> As2Expr {
    let operand = ItemTokens::as2_parsed(object);
    let kind = match op {
        UnOp::PostInc => UnaryOperator::Increment(Affix::Postfix),
        UnOp::PostDec => UnaryOperator::Decrement(Affix::Postfix),
        _ => {
            return As2Spanned::new(
                As2Span::default(),
                As2ExprKind::Placeholder(format!("{object}{}", op.text())),
            );
        }
    };
    As2Spanned::new(
        As2Span::default(),
        As2ExprKind::UnaryOperator(kind, Box::new(operand)),
    )
}
