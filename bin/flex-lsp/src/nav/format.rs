//! Declaration-signature formatting for hover (see `super`).
//! Everything here renders from real AST fields; defaults and
//! initializers are sliced from the declaring file's text.

use asc_frontend::ast::{ClassDef, FunctionDef, FunctionSig, InterfaceDef, Param, TypeExpression};
use asc_frontend::semantics::{BindingKind, SymbolHit};

/// Fallback signature from the hit alone (kind/name/declared type),
/// used when the declaring AST node is not found.
pub(super) fn fallback(hit: &SymbolHit) -> String {
    let ty = hit
        .declared_type
        .as_ref()
        .map_or_else(String::new, |t| format!(": {t}"));
    match &hit.kind {
        BindingKind::Var => format!("var {}{ty}", hit.name),
        BindingKind::Const => format!("const {}{ty}", hit.name),
        BindingKind::Param => format!("{}{ty}", hit.name),
        BindingKind::Function => format!("function {}", hit.name),
        BindingKind::Class => format!("class {}", hit.name),
        BindingKind::Interface => format!("interface {}", hit.name),
        BindingKind::Namespace => format!("namespace {}", hit.name),
        BindingKind::Import { path, .. } => format!("import {path}"),
        BindingKind::Builtin => hit.name.clone(),
    }
}

pub(super) fn attrs_prefix(attrs: &[String]) -> String {
    if attrs.is_empty() {
        String::new()
    } else {
        format!("{} ", attrs.join(" "))
    }
}

pub(super) fn source_slice(text: &str, span: asc_frontend::lexer::Span) -> Option<String> {
    let sliced = text.get(span.offset..span.end())?.trim();
    (!sliced.is_empty()).then(|| sliced.to_string())
}

pub(super) fn format_params(sig: &FunctionSig, text: &str) -> String {
    sig.params
        .iter()
        .map(|p| format_param(p, text))
        .collect::<Vec<_>>()
        .join(", ")
}

/// One parameter rendered as written (`...name: Type = default`).
pub(super) fn format_param(p: &Param, text: &str) -> String {
    let rest = if p.rest { "..." } else { "" };
    let ty =
        p.ty.as_ref()
            .map_or_else(String::new, |t| format!(": {}", t.qualified()));
    let default = p
        .default
        .as_ref()
        .and_then(|e| source_slice(text, e.span))
        .map_or_else(String::new, |s| format!(" = {s}"));
    format!("{rest}{}{ty}{default}", p.name)
}

pub(super) fn format_return(sig: &FunctionSig) -> String {
    sig.return_type
        .as_ref()
        .map_or_else(String::new, |t| format!(": {}", t.qualified()))
}

pub(super) fn format_function(f: &FunctionDef, text: &str) -> String {
    let accessor = if f.is_getter {
        "get "
    } else if f.is_setter {
        "set "
    } else {
        ""
    };
    format!(
        "{}function {}{}({}){}",
        attrs_prefix(&f.attrs),
        accessor,
        f.name.as_deref().unwrap_or_default(),
        format_params(&f.sig, text),
        format_return(&f.sig),
    )
}

pub(super) fn type_list(types: &[TypeExpression]) -> String {
    types
        .iter()
        .map(TypeExpression::qualified)
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn format_class(c: &ClassDef) -> String {
    use std::fmt::Write as _;
    let mut out = format!("{}class {}", attrs_prefix(&c.attrs), c.name);
    if let Some(base) = &c.base {
        let _ = write!(out, " extends {}", base.qualified());
    }
    if !c.interfaces.is_empty() {
        let _ = write!(out, " implements {}", type_list(&c.interfaces));
    }
    out
}

pub(super) fn format_interface(i: &InterfaceDef) -> String {
    use std::fmt::Write as _;
    let mut out = format!("{}interface {}", attrs_prefix(&i.attrs), i.name);
    if !i.bases.is_empty() {
        let _ = write!(out, " extends {}", type_list(&i.bases));
    }
    out
}
