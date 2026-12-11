//! Semantics: Small helpers shared by the semantic passes.

use super::symbols::{ItemInfo, PackageSymbols};
use crate::ast::{FunctionDef, Stmt};
use crate::lexer::Span;

pub(crate) fn package_has(p: &PackageSymbols, name: &str) -> bool {
    classes_and_interfaces(p, name).is_some()
        || p.namespaces.contains_key(name)
        || p.functions.contains_key(name)
        || p.variables.contains_key(name)
}

/// Class or interface entry for a simple name.
pub(crate) fn classes_and_interfaces<'a>(
    p: &'a PackageSymbols,
    name: &str,
) -> Option<&'a ItemInfo> {
    p.classes.get(name).or_else(|| p.interfaces.get(name))
}

/// Position trailer on strict-method error messages: driver adapters join
/// diagnostics with `"; "` and drop spans, so the source position rides in
/// the message text. `mxmlc-cli` strips the trailer and renders the
/// reference `file(line): col: N` block with the source excerpt + caret.
/// The trailer contains no `"; "`, so adapter joining never corrupts it.
pub(crate) fn position_trailer(span: &Span) -> String {
    format!(" [at {}:{}]", span.line, span.column)
}

/// UpperCamel names may be types (`SomeVO(…)` casts); lowercase names
/// cannot be.
pub(crate) fn starts_uppercase(name: &str) -> bool {
    name.chars().next().is_some_and(char::is_uppercase)
}

pub(crate) fn qualify(package: Option<&str>, name: &str) -> String {
    match package {
        Some(pkg) if !pkg.is_empty() => format!("{pkg}.{name}"),
        _ => name.to_string(),
    }
}

/// Method names include getters/setters under their property name.
pub(crate) fn accessor_name(f: &FunctionDef) -> Option<String> {
    f.name.clone()
}

pub(crate) fn stmt_span(stmt: &Stmt) -> Span {
    match stmt {
        Stmt::NamespaceDef { span, .. } => *span,
        _ => Span::default(),
    }
}
