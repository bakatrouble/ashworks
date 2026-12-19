//! Semantics: Small helpers shared by the semantic passes.

use super::core::UseKind;
use super::symbols::{ItemInfo, PackageSymbols, Severity};
use asc_parser::ast::{FunctionDef, Stmt, StmtKind, TypeExpression};
use asc_parser::diag::AscCode;
use asc_parser::lexer::Span;

pub(crate) fn package_has(p: &PackageSymbols, name: &str) -> bool {
    classes_and_interfaces(p, name).is_some()
        || p.namespaces.contains_key(name)
        || p.functions.contains_key(name)
        || p.variables.contains_key(name)
}

/// External-package test over a structured import path (segment-aware
/// package-prefix test, equivalent on parser-produced paths).
pub(crate) fn is_external_path(path: &asc_parser::ast::ImportPath) -> bool {
    let package = path.package();
    super::core::EXTERNAL_PREFIXES
        .iter()
        .any(|p| package.starts_with_package_str(p))
}

/// `true` for the keyword attributes the parser accepts in `parse_attrs`
/// (`public`, `static`, …). Anything else in an attribute list is a
/// user-namespace qualifier (`nsA function f`).
#[must_use]
pub(crate) fn is_keyword_attr(attr: &str) -> bool {
    matches!(
        attr,
        "public"
            | "private"
            | "protected"
            | "internal"
            | "static"
            | "final"
            | "override"
            | "dynamic"
            | "native"
    )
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

/// Off-strict silence for unresolved uses (`useStaticSemantics()`,
/// `SymbolTable.java:224`): with `-strict=false`, lowercase loads and
/// plain undefined calls stay silent (dynamic lookup, probed against
/// the reference); uppercase names keep their open-world warnings.
pub(crate) fn off_strict_silent(kind: UseKind, name: &str, binds: bool) -> bool {
    let head = name.split('.').next().unwrap_or(name);
    match kind {
        UseKind::Load | UseKind::CallBase => !starts_uppercase(head),
        UseKind::BareCall | UseKind::NewCall => !starts_uppercase(name) || binds,
        _ => false,
    }
}

pub(crate) fn qualify(package: Option<&str>, name: &str) -> String {
    match package {
        Some(pkg) if !pkg.is_empty() => format!("{pkg}.{name}"),
        _ => name.to_string(),
    }
}

/// Method names include getters/setters under their property name.
pub(crate) fn accessor_name(f: &FunctionDef) -> Option<String> {
    f.name.map(|name| name.to_string())
}

pub(crate) fn stmt_span(stmt: &Stmt) -> Span {
    match &stmt.kind {
        StmtKind::NamespaceDef { span, .. } => *span,
        _ => Span::default(),
    }
}

/// Span of the token after `span`'s first character (the `.`-prefixed
/// selector span → the member name the reference points at).
pub(crate) fn after_dot(span: Span) -> Span {
    Span {
        offset: span.offset + 1,
        len: span.len.saturating_sub(1),
        line: span.line,
        column: span.column + 1,
    }
}

/// Printed form of a type (`Vector.<T>`, nullable `?`).
pub(crate) fn print_ty(ty: &TypeExpression) -> String {
    let mut out = ty.base.clone();
    if !ty.args.is_empty() {
        use std::fmt::Write as _;
        let args: Vec<String> = ty.args.iter().map(print_ty).collect();
        let _ = write!(out, ".<{}>", args.join(","));
    }
    if ty.nullable {
        out.push('?');
    }
    out
}

/// Playerglobal / top-level builtins bound in the global scope.
pub(crate) const BUILTINS: &[&str] = &[
    "trace",
    // avmplus acceptance-shell globals (the shell, not the player).
    "print",
    "TEST",
    "undefined",
    "NaN",
    "Infinity",
    "parseInt",
    "parseFloat",
    "isNaN",
    "isFinite",
    "decodeURI",
    "encodeURI",
    "decodeURIComponent",
    "encodeURIComponent",
    "escape",
    "unescape",
    "arguments",
    "AS3",
    "Array",
    "Boolean",
    "Class",
    "Date",
    "Error",
    "ArgumentError",
    "DefinitionError",
    "EvalError",
    "RangeError",
    "ReferenceError",
    "SecurityError",
    "SyntaxError",
    "TypeError",
    "URIError",
    "VerifyError",
    "Function",
    "int",
    "uint",
    "Number",
    "Object",
    "RegExp",
    "String",
    "Vector",
    "XML",
    "XMLList",
    "Namespace",
    "QName",
    "Math",
];

/// Printed form of a type annotation for accessor comparison (`*` when
/// absent, matching the untyped default).
pub(crate) fn printed_ty(ty: Option<&TypeExpression>) -> String {
    ty.map_or_else(|| "*".to_string(), print_ty)
}

/// Diagnostic code for one unresolved use, from the use kind and
/// severity (`kError_UnfoundProperty` 1120 for lowercase loads).
pub(crate) fn unresolved_code(kind: UseKind, unfound: bool, severity: Severity) -> AscCode {
    if unfound {
        return AscCode::UnfoundProperty;
    }
    if severity != Severity::Error {
        return AscCode::Uncoded;
    }
    match kind {
        UseKind::BareCall | UseKind::NewCall | UseKind::MethodCall => AscCode::UndefinedMethod,
        UseKind::MemberAccess | UseKind::StoreMemberAccess => AscCode::StrictUndefinedProperty,
        UseKind::Type | UseKind::CastAs | UseKind::CastIs | UseKind::CastInstanceOf => {
            AscCode::UnknownType
        }
        _ => AscCode::Uncoded,
    }
}

/// Short segment + span of a dotted type name (`helpers.Util` errors
/// as `Util` at the short segment's own column), probed.
pub(crate) fn type_short_span<'a>(name: &'a str, span: &Span) -> (&'a str, Span) {
    match name.rsplit_once('.') {
        Some((_, last)) => {
            let skip = name.len() - last.len();
            let span = Span {
                offset: span.offset + skip,
                column: span.column + u32::try_from(skip).unwrap_or(u32::MAX),
                ..*span
            };
            (last, span)
        }
        None => (name, *span),
    }
}
