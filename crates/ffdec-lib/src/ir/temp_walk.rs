// SPDX-License-Identifier: LGPL-3.0-or-later
//! Temp walks over the IR (FLEX-282): nested
//! set-temporary collection for `handleSetTemporaryDeclarations`
//! mirroring `visitRecursivelyNoBlock`
//! (`GraphTargetItem.java:1063`), memoized side-effect
//! queries over shared dup-subtree `Rc`s, and the shared
//! temp-declaration header text. Sibling of
//! [`super::traverse`] (split for the layout gate).

use std::collections::HashSet;
use std::rc::Rc;

use super::{Dialect, ExprKind, ExprRef, Stmt};

/// Temp indices of nested set-temporaries under `top`
/// (Java `visitRecursivelyNoBlock` from the item's
/// children; `top` itself excluded). Nested set-temporaries
/// convert to counted opaque captures, so their index is
/// parsed from the captured `_temp_N` text prefix.
#[must_use]
pub fn collect_nested_temps(top: &Stmt, dialect: Dialect) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    let mut visited = HashSet::new();
    for expr in top.no_block_exprs() {
        collect_nested_temps_expr(&expr, dialect, &mut out, &mut visited);
    }
    if top.descends_no_block(dialect) {
        for sub in top.subs() {
            for stmt in sub {
                collect_nested_temps_stmt(stmt, dialect, &mut out, &mut visited);
            }
        }
    }
    out
}

/// Nested set-temporary indices inside one expression
/// (legacy `visitNoBlock` from that item: children only).
#[must_use]
pub fn collect_nested_temps_in_expr(expr: &ExprRef, dialect: Dialect) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    let mut visited = HashSet::new();
    for child in super::query::children(expr) {
        collect_nested_temps_expr(&child, dialect, &mut out, &mut visited);
    }
    // As2Function bodies are not in `children()`; descend
    // like the statement walk does.
    if let ExprKind::As2Function { body, .. } = &expr.kind {
        for stmt in body {
            collect_nested_temps_stmt(stmt, dialect, &mut out, &mut visited);
        }
    }
    out
}

fn collect_nested_temps_stmt(
    stmt: &Stmt,
    dialect: Dialect,
    out: &mut Vec<i32>,
    visited: &mut HashSet<usize>,
) {
    match stmt {
        Stmt::TempAssign { index, value } => {
            out.push(*index);
            if let Some(v) = value {
                collect_nested_temps_expr(v, dialect, out, visited);
            }
            return;
        }
        Stmt::TempDecl { index, value, .. } => {
            out.push(*index);
            collect_nested_temps_expr(value, dialect, out, visited);
            return;
        }
        Stmt::CapturedDecl { defs, .. } => {
            out.extend(defs.iter().copied());
            return;
        }
        // Declaration tokens lose assigned-value subtrees
        // at conversion; assignment-form temp references
        // in the rendered text count as nested definitions.
        Stmt::Decl(tokens) => {
            scan_set_temp_defs(&super::tokens::tokens_to_string(tokens), out);
            return;
        }
        _ => {}
    }
    for expr in stmt.no_block_exprs() {
        collect_nested_temps_expr(&expr, dialect, out, visited);
    }
    if stmt.descends_no_block(dialect) {
        for sub in stmt.subs() {
            for child in sub {
                collect_nested_temps_stmt(child, dialect, out, visited);
            }
        }
    }
}

fn collect_nested_temps_expr(
    expr: &ExprRef,
    dialect: Dialect,
    out: &mut Vec<i32>,
    visited: &mut HashSet<usize>,
) {
    // Java `visitRecursivelyNoBlock` identity-visited set.
    if !visited.insert(Rc::as_ptr(expr).cast::<()>() as usize) {
        return;
    }
    match &expr.kind {
        // Structured set-temporary expressions collect
        // directly (value subtree walked below).
        ExprKind::Temp {
            index, set: true, ..
        } => out.push(*index),
        // `LocalRegAvm2Item` default visit walks only the
        // base value, never `computedValue` (see traverse).
        ExprKind::Local { .. } => return,
        ExprKind::Opaque { name, rendered, .. } if name.as_ref() == "SetTemporaryItem" => {
            if let Some(index) = parse_set_temporary_index(rendered) {
                out.push(index);
            }
            return;
        }
        ExprKind::As2Function { body, .. } => {
            for stmt in body {
                collect_nested_temps_stmt(stmt, dialect, out, visited);
            }
            return;
        }
        _ => {}
    }
    for child in super::query::children(expr) {
        collect_nested_temps_expr(&child, dialect, out, visited);
    }
}

/// Collects indices of assignment-form temp definitions
/// (`_temp_N = …` / `var _temp_N:* = …`) in captured text.
fn scan_set_temp_defs(text: &str, out: &mut Vec<i32>) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i + 6 <= bytes.len() {
        if bytes[i..].starts_with(b"_temp_") {
            let mut j = i + 6;
            let negative = j < bytes.len() && bytes[j] == b'-';
            if negative {
                j += 1;
            }
            let start = j;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > start
                && let Ok(mut n) = text[start..j].parse::<i32>()
            {
                if negative {
                    n = -n;
                }
                // Definition forms only: `_temp_N =` or
                // `_temp_N:* =` (rendered spacing may vary:
                // accept optional `:*` then optional spaces
                // then `=` not followed by `=`).
                let mut k = j;
                if bytes[k..].starts_with(b":*") {
                    k += 2;
                }
                while k < bytes.len() && bytes[k] == b' ' {
                    k += 1;
                }
                if k < bytes.len()
                    && bytes[k] == b'='
                    && !(k + 1 < bytes.len() && bytes[k + 1] == b'=')
                {
                    out.push(n);
                }
            }
            i = j.max(i + 6);
        } else {
            i += 1;
        }
    }
}

/// Parses the temp index from a captured `SetTemporaryItem`
/// rendering (`_temp_N = …` or AS3 declaration
/// `var _temp_N:* = …`).
fn parse_set_temporary_index(rendered: &str) -> Option<i32> {
    let rest = rendered.strip_prefix("var ").unwrap_or(rendered);
    let rest = rest.strip_prefix("_temp_")?;
    let (sign, digits) = match rest.strip_prefix('-') {
        Some(stripped) => (-1i32, stripped),
        None => (1i32, rest),
    };
    let digits: String = digits.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<i32>().ok().map(|n| sign * n)
}

/// Legacy-faithful `hasSideEffect` over the IR, memoized
/// by `Rc` identity (the unmemoized walk re-walks shared
/// operands per reference and is exponential on dup chains).
///
/// This is deliberately NOT `query::has_side_effect` (the
/// semantic fold used by simplification): the legacy
/// per-type overrides default to `false`
/// (`GraphTargetItem.java` default) and only selected
/// families delegate to children (`BinaryOpItemBase`,
/// `UnaryOpItemBase`, dup/temp wrappers, `NewArray`/
/// `NewObject`). Call/set/inc-dec families hardcode
/// `true`; wrappers such as `Coerce`/`Convert`, member/
/// slot/lex reads, ternary/comma/paren and AS2
/// class/interface items do not override and stay `false`
/// even over call children. `removeUnreadSetTemporaries`
/// (Java `Graph.java:1730`) tested exactly this predicate
/// on the legacy root value item, so the IR pass must
/// mirror it per kind. Known conflation: IR `Assign` also
/// carries `InitPropertyAvm2Item` (legacy `false`); the
/// set-family `true` arms dominate in practice.
pub fn has_side_effect_memo<S: std::hash::BuildHasher>(
    expr: &ExprRef,
    memo: &mut std::collections::HashMap<usize, bool, S>,
) -> bool {
    let key = Rc::as_ptr(expr).cast::<()>() as usize;
    if let Some(hit) = memo.get(&key) {
        return *hit;
    }
    let result = match &expr.kind {
        // Hardcoded-`true` legacy families.
        ExprKind::As2Store { .. }
        | ExprKind::As2VarDecl { .. }
        | ExprKind::As2Function { .. }
        | ExprKind::As2StrictMode { .. }
        | ExprKind::Call { .. }
        | ExprKind::CallMethod { .. }
        | ExprKind::New { .. }
        | ExprKind::SuperCall { .. }
        | ExprKind::SuperConstruct { .. }
        | ExprKind::Assign { .. }
        | ExprKind::AssignLocal { .. }
        | ExprKind::Swap
        | ExprKind::Pop(None, _)
        | ExprKind::Unary {
            op:
                super::UnOp::PreInc | super::UnOp::PreDec | super::UnOp::PostInc | super::UnOp::PostDec,
            ..
        } => true,
        // `PopItem`: resolved pops delegate to the value.
        ExprKind::Pop(Some(value), _) => has_side_effect_memo(value, memo),
        // Default-`false` legacy families (no override).
        // Port quirks mirrored for pass parity: `NotItem`
        // and `AndItem`/`OrItem` wrap their bases without a
        // `hasSideEffect` override in the port (Java
        // delegates via inheritance), so they read `false`
        // here exactly as the legacy passes saw them.
        ExprKind::Unary {
            op: super::UnOp::Not,
            ..
        }
        | ExprKind::Binary {
            op: super::BinOp::And | super::BinOp::Or,
            ..
        }
        | ExprKind::Lit(_)
        | ExprKind::Local { .. }
        | ExprKind::Global
        | ExprKind::GetLex { .. }
        | ExprKind::This { .. }
        | ExprKind::Slot { .. }
        | ExprKind::Member { .. }
        | ExprKind::Index { .. }
        | ExprKind::GetDefByName { .. }
        | ExprKind::SuperMember { .. }
        | ExprKind::NameExpr { .. }
        | ExprKind::FunctionRef { .. }
        | ExprKind::FindProperty { .. }
        | ExprKind::Conditional { .. }
        | ExprKind::Comma(_)
        | ExprKind::Coerce { .. }
        | ExprKind::Convert { .. }
        | ExprKind::Delete { .. }
        | ExprKind::ApplyType { .. }
        | ExprKind::Descendants { .. }
        | ExprKind::Next { .. }
        | ExprKind::HasNext { .. }
        | ExprKind::CheckFilter { .. }
        | ExprKind::GetVariable { .. }
        | ExprKind::Paren(_)
        | ExprKind::IncAmt { .. }
        | ExprKind::Default
        | ExprKind::Empty
        | ExprKind::As2Class { .. }
        | ExprKind::As2Interface { .. } => false,
        ExprKind::Opaque { name, .. } => name.as_ref() == "InvalidAvm2Item",
        // Delegating families: binary/unary operands, temp
        // wrappers, array/object literals.
        _ => super::query::children(expr)
            .iter()
            .any(|child| has_side_effect_memo(child, memo)),
    };
    memo.insert(key, result);
    result
}

/// Shared temp-declaration header text (Java dialect
/// `writeTemporaryDeclaration`: AS3 `var _temp_N:* = `,
/// AS2 `var _temp_N = `; suffix is empty upstream,
/// `SHOW_SUFFIX = false` in `SetTemporaryItem`).
#[must_use]
pub fn temp_decl_header(dialect: Dialect, index: i32) -> Rc<str> {
    match dialect {
        Dialect::As3 => Rc::from(format!("var _temp_{index}:* = ").as_str()),
        Dialect::As2 => Rc::from(format!("var _temp_{index} = ").as_str()),
    }
}
