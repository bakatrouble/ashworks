// SPDX-License-Identifier: LGPL-3.0-or-later
//! Header text parsing for `NewFunctionAVM2Item`:
//! parameter-list and type texts (from the MethodInfo
//! header builders) become structured `Param` / `TypeRef`
//! nodes.

use ash_ast::as3::ast::{FunctionDef, FunctionSig, Param, Stmt as As3Stmt, TypeRef};
use ash_ids::Symbol;

use crate::graph::item_tokens::ItemTokens;

/// Function definition from header texts and body text
/// (`None` when the body does not reparse as statements).
pub(super) fn function_def(
    name: &str,
    params_toks: &str,
    return_toks: &str,
    body_text: &str,
) -> Option<FunctionDef> {
    // Comment-carrying bodies (recursive-reference stubs,
    // pushed comments) keep the legacy text form: the
    // parser drops comments as trivia.
    if body_text.contains("/*")
        || body_text
            .lines()
            .any(|line| line.trim_start().starts_with("//"))
    {
        return None;
    }
    let body: Vec<As3Stmt> = if body_text.trim().is_empty() {
        Vec::new()
    } else {
        match ash_asc_parser::parser::parse(body_text) {
            Ok(program) if program.packages.is_empty() => program.statements,
            _ => return None,
        }
    };
    let sig = FunctionSig::new(
        parse_params(params_toks),
        if return_toks.is_empty() {
            None
        } else {
            Some(type_ref_of(return_toks))
        },
    );
    let name = (!name.is_empty()).then(|| Symbol::intern(name));
    Some(FunctionDef::new(name, sig).with_statements(body))
}

/// Printed type text as a structured type reference
/// (raw form when it does not reparse identically, so
/// the printed spelling is preserved either way).
pub(super) fn type_ref_of(text: &str) -> TypeRef {
    let ty = TypeRef::from_printed_spanless(text);
    if ty.printed() == text {
        ty
    } else {
        TypeRef::raw_spanless(text.to_string())
    }
}

/// Parameter-list text (`a: int = 1, ...rest`) as
/// structured parameters (top-level comma split).
pub(super) fn parse_params(text: &str) -> Vec<Param> {
    let mut parts: Vec<String> = Vec::new();
    let mut depth = 0i32;
    let mut in_str: Option<char> = None;
    let mut escaped = false;
    let mut cur = String::new();
    for ch in text.chars() {
        if let Some(q) = in_str {
            cur.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                in_str = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                in_str = Some(ch);
                cur.push(ch);
            }
            '(' | '[' | '{' | '<' => {
                depth += 1;
                cur.push(ch);
            }
            ')' | ']' | '}' | '>' => {
                depth -= 1;
                cur.push(ch);
            }
            ',' if depth == 0 => parts.push(std::mem::take(&mut cur)),
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        parts.push(cur);
    }
    parts
        .iter()
        .filter_map(|part| {
            let part = part.trim();
            if part.is_empty() {
                return None;
            }
            let (rest, part) = match part.strip_prefix("...") {
                Some(r) => (true, r.trim()),
                None => (false, part),
            };
            let (name_ty, default) = match part.split_once('=') {
                Some((l, r)) => (l.trim(), Some(r.trim())),
                None => (part, None),
            };
            let (name, ty) = match name_ty.split_once(':') {
                Some((n, t)) => (n.trim(), Some(type_ref_of(t.trim()))),
                None => (name_ty, None),
            };
            if name.is_empty() {
                return None;
            }
            let param = Param::new(Symbol::intern(name))
                .with_type(ty)
                .with_rest_parameter(rest);
            Some(match default {
                Some(d) => param.with_default(Some(ItemTokens::as3_parsed(d))),
                None => param,
            })
        })
        .collect()
}
