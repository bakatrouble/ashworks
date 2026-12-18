//! Range/detail construction helpers for `super` (the walker):
//! `DocumentSymbol` assembly, flat-form conversion, and the
//! end-offset derivations described in the module docs there.

use asc_frontend::ast::{FunctionSig, TypeExpression, VarDef};
use asc_frontend::lexer::{Span, Token, TokenKind};
use serde_json::{Value, json};

use crate::positions::PositionEncoding;

use super::super::span_range;

/// One `DocumentSymbol` value; `detail` and `children` are
/// omitted when empty.
#[allow(
    clippy::too_many_arguments,
    reason = "one DocumentSymbol field per argument, construction-site readability"
)]
pub(super) fn symbol(
    text: &str,
    name: &str,
    kind: u32,
    range: (usize, usize),
    selection: Span,
    detail: Option<String>,
    children: &[Value],
    encoding: PositionEncoding,
) -> Value {
    let range = Span {
        offset: range.0,
        len: range.1.saturating_sub(range.0),
        line: 0,
        column: 0,
    };
    let mut value = json!({
        "name": name,
        "kind": kind,
        "range": span_range(text, range, encoding),
        "selectionRange": span_range(text, selection, encoding),
    });
    if let Some(detail) = detail.filter(|detail| !detail.is_empty()) {
        value["detail"] = json!(detail);
    }
    if !children.is_empty() {
        value["children"] = Value::Array(children.to_vec());
    }
    value
}

/// Flatten hierarchical symbols depth-first into
/// `SymbolInformation[]` entries for `uri`.
pub(super) fn flatten(symbols: &[Value], uri: &str, container: Option<&str>, out: &mut Vec<Value>) {
    for entry in symbols {
        let name = entry["name"].as_str().unwrap_or_default();
        let mut flat = json!({
            "name": entry["name"],
            "kind": entry["kind"],
            "location": {"uri": uri, "range": entry["selectionRange"]},
        });
        if let Some(container) = container {
            flat["containerName"] = json!(container);
        }
        out.push(flat);
        if let Some(children) = entry["children"].as_array() {
            flatten(children, uri, Some(name), out);
        }
    }
}

/// End offset of a `var`/`const` declaration: the furthest
/// binding-name, type, or initializer end.
pub(super) fn var_end(var: &VarDef) -> usize {
    var.bindings
        .iter()
        .map(|binding| {
            let mut end = binding.span.end();
            if let Some(ty) = &binding.ty {
                end = end.max(ty.span.end());
            }
            if let Some(init) = &binding.init {
                end = end.max(init.span.end());
            }
            end
        })
        .max()
        .unwrap_or(var.span.end())
}

/// End offset of a signature: the furthest parameter
/// (name/type/default) or return-type end.
pub(super) fn sig_end(sig: &FunctionSig, name_span: Option<Span>) -> usize {
    let mut end = name_span.map_or(0, |span| span.end());
    for param in &sig.params {
        end = end.max(param.span.end());
        if let Some(ty) = &param.ty {
            end = end.max(ty.span.end());
        }
        if let Some(default) = &param.default {
            end = end.max(default.span.end());
        }
    }
    if let Some(return_type) = &sig.return_type {
        end = end.max(return_type.span.end());
    }
    end
}

/// `"extends A, B"` for an interface's bases; `None` when it
/// extends nothing.
pub(super) fn bases_detail(bases: &[TypeExpression]) -> Option<String> {
    (!bases.is_empty()).then(|| {
        let list = bases
            .iter()
            .map(TypeExpression::qualified)
            .collect::<Vec<_>>()
            .join(", ");
        format!("extends {list}")
    })
}

/// `"extends B implements I, J"` for classes. `None` when the
/// class neither extends nor implements anything.
pub(super) fn inheritance_detail(
    base: Option<&TypeExpression>,
    interfaces: &[TypeExpression],
) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(base) = base {
        parts.push(format!("extends {}", base.qualified()));
    }
    if !interfaces.is_empty() {
        let list = interfaces
            .iter()
            .map(TypeExpression::qualified)
            .collect::<Vec<_>>()
            .join(", ");
        parts.push(format!("implements {list}"));
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

pub(super) fn nonempty(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

/// Offset of the last `kind` token starting before `before`.
pub(super) fn keyword_before(tokens: &[Token], kind: &TokenKind, before: usize) -> Option<usize> {
    tokens
        .iter()
        .rfind(|token| &token.kind == kind && token.span.offset < before)
        .map(|token| token.span.offset)
}

/// End offset of the brace block whose opening `{` is the
/// first one at or after `from`, matched over real tokens.
pub(crate) fn brace_end(tokens: &[Token], from: usize) -> Option<usize> {
    let mut depth = 0usize;
    for token in tokens {
        if token.span.offset < from && depth == 0 {
            continue;
        }
        match token.kind {
            TokenKind::LBrace => depth += 1,
            TokenKind::RBrace if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    return Some(token.span.end());
                }
            }
            _ => {}
        }
    }
    None
}
