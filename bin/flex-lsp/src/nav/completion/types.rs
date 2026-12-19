//! Type/member collection for `super` (the completion
//! walker): open-document type enumeration and inherited
//! member listing. See the module docs there for the rules.

use std::collections::HashSet;

use asc_frontend::ast::{
    ClassDef, InterfaceDef, InterfaceMember, PackageItem, Stmt, StmtKind, TypeRef, VarBinding,
    VarDef,
};
use asc_frontend::lexer::Span;

use crate::documents::Document;

use super::super::Parsed;
use super::super::child_stmts;
use super::super::format::{attrs_prefix, format_function, format_params, format_return};

/// One collected member before mode/access filtering.
#[derive(Debug)]
pub(super) struct Member {
    pub(super) name: String,
    /// LSP `CompletionItemKind`: method 2, field 5, property 10,
    /// constant 21.
    pub(super) kind: u32,
    pub(super) detail: String,
    pub(super) is_static: bool,
    pub(super) is_private: bool,
    /// `(document URI, type name)` declaring this member.
    pub(super) declaring: (String, String),
}

/// One class/interface declaration found in an open document.
pub(super) enum TypeDef<'a> {
    Class(&'a ClassDef),
    Interface(&'a InterfaceDef),
}

pub(super) struct TypeCand<'a> {
    pub(super) package: Option<String>,
    pub(super) doc: &'a Document,
    pub(super) def: TypeDef<'a>,
}

impl TypeCand<'_> {
    pub(super) fn name(&self) -> &str {
        match &self.def {
            TypeDef::Class(class) => &class.name,
            TypeDef::Interface(interface) => &interface.name,
        }
    }

    pub(super) fn name_span(&self) -> Option<Span> {
        match &self.def {
            TypeDef::Class(class) => class.name_span,
            TypeDef::Interface(interface) => interface.name_span,
        }
    }

    /// Declaration keyword offset (range start for containment).
    pub(super) fn start(&self) -> usize {
        match &self.def {
            TypeDef::Class(class) => class.span.offset,
            TypeDef::Interface(interface) => interface.span.offset,
        }
    }
}

pub(super) fn type_key(cand: &TypeCand<'_>) -> (String, String) {
    (cand.doc.uri.clone(), cand.name().to_string())
}

/// Every class/interface declaration in the parsed documents,
/// each with its enclosing package name.
pub(super) fn collect_types<'a>(parsed: &'a [Parsed<'a>]) -> Vec<TypeCand<'a>> {
    let mut out = Vec::new();
    for entry in parsed {
        for package in &entry.program.packages {
            for item in &package.items {
                if let PackageItem::Stmt(stmt) = item {
                    collect_type_stmts(stmt, package.name.as_deref(), entry.doc, &mut out);
                }
            }
        }
        for stmt in &entry.program.statements {
            collect_type_stmts(stmt, None, entry.doc, &mut out);
        }
    }
    out
}

fn collect_type_stmts<'a>(
    stmt: &'a Stmt,
    package: Option<&str>,
    doc: &'a Document,
    out: &mut Vec<TypeCand<'a>>,
) {
    match &stmt.kind {
        StmtKind::Class(class) => out.push(TypeCand {
            package: package.map(str::to_string),
            doc,
            def: TypeDef::Class(class),
        }),
        StmtKind::Interface(interface) => out.push(TypeCand {
            package: package.map(str::to_string),
            doc,
            def: TypeDef::Interface(interface),
        }),
        _ => {}
    }
    for child in child_stmts(stmt) {
        collect_type_stmts(child, package, doc, out);
    }
}

/// Short (last-segment) name of a printed type.
pub(super) fn short_name(declared: &str) -> &str {
    let trimmed = declared.trim_end_matches('?');
    trimmed.rsplit(['.', ':']).next().unwrap_or(trimmed)
}

/// Package part of a qualified printed type, when present.
pub(super) fn qualified_package(declared: &str) -> Option<&str> {
    let trimmed = declared.trim_end_matches('?');
    trimmed.rfind(['.', ':']).map(|at| &trimmed[..at])
}

/// First type named `name` in URI order, preferring one in
/// `qualified_package` (else `prefer_package`).
pub(super) fn find_by_name<'a>(
    types: &'a [TypeCand<'a>],
    name: &str,
    qualified_package: Option<&str>,
    prefer_package: Option<&str>,
) -> Option<usize> {
    let preferred = qualified_package.or(prefer_package);
    let first_named = types.iter().position(|cand| cand.name() == name)?;
    let preferred_hit = preferred.and_then(|package| {
        types
            .iter()
            .position(|cand| cand.name() == name && cand.package.as_deref() == Some(package))
    });
    Some(preferred_hit.unwrap_or(first_named))
}

/// The type a `extends`/`implements` expression names,
/// preferring the referring type's package.
fn find_by_type_expr<'a>(
    types: &'a [TypeCand<'a>],
    expr: &TypeRef,
    prefer_package: Option<&str>,
) -> Option<usize> {
    let head = expr.head();
    find_by_name(
        types,
        short_name(&head),
        qualified_package(&head),
        prefer_package,
    )
}

/// Append a type's members, then its base chain's, then its
/// interfaces' (cycle-guarded by `(uri, name)`).
pub(super) fn collect_members(
    index: usize,
    types: &[TypeCand<'_>],
    cursor_doc: &Document,
    modified: &str,
    out: &mut Vec<Member>,
    visited: &mut HashSet<(String, String)>,
) {
    let cand = &types[index];
    if !visited.insert(type_key(cand)) {
        return;
    }
    let text = detail_text(cand, cursor_doc, modified);
    match &cand.def {
        TypeDef::Class(class) => {
            for member in &class.members {
                add_member_stmt(member, cand, text, out);
            }
            if let Some(base) = &class.base
                && let Some(base_index) = find_by_type_expr(types, base, cand.package.as_deref())
            {
                collect_members(base_index, types, cursor_doc, modified, out, visited);
            }
            for interface in &class.interfaces {
                if let Some(iface_index) =
                    find_by_type_expr(types, interface, cand.package.as_deref())
                {
                    collect_members(iface_index, types, cursor_doc, modified, out, visited);
                }
            }
        }
        TypeDef::Interface(interface) => {
            for member in &interface.members {
                add_interface_member(member, cand, text, out);
            }
            for base in &interface.bases {
                if let Some(base_index) = find_by_type_expr(types, base, cand.package.as_deref()) {
                    collect_members(base_index, types, cursor_doc, modified, out, visited);
                }
            }
        }
    }
}

/// Source text whose spans match `cand`'s parsed program: the
/// dummy-patched text for the cursor document, else the
/// document's own text (detail slicing only).
fn detail_text<'a>(cand: &TypeCand<'a>, cursor_doc: &Document, modified: &'a str) -> &'a str {
    if cand.doc.uri == cursor_doc.uri {
        modified
    } else {
        &cand.doc.text
    }
}

fn has_attr(attrs: &[String], attr: &str) -> bool {
    attrs.iter().any(|candidate| candidate == attr)
}

fn add_member_stmt(stmt: &Stmt, cand: &TypeCand<'_>, text: &str, out: &mut Vec<Member>) {
    let declaring = type_key(cand);
    match &stmt.kind {
        StmtKind::Var(var) => {
            for binding in &var.bindings {
                out.push(Member {
                    name: binding.name.to_string(),
                    kind: if var.is_const { 21 } else { 5 },
                    detail: var_detail(var, binding),
                    is_static: has_attr(&var.attrs, "static"),
                    is_private: has_attr(&var.attrs, "private"),
                    declaring: declaring.clone(),
                });
            }
        }
        StmtKind::Function(function) => {
            let Some(name) = function.name.as_deref() else {
                return;
            };
            // Constructors are not completable members.
            if name == cand.name() && !function.is_getter && !function.is_setter {
                return;
            }
            out.push(Member {
                name: name.to_string(),
                kind: if function.is_getter || function.is_setter {
                    10
                } else {
                    2
                },
                detail: format_function(function, text),
                is_static: has_attr(&function.attrs, "static"),
                is_private: has_attr(&function.attrs, "private"),
                declaring,
            });
        }
        _ => {}
    }
}

fn add_interface_member(
    member: &InterfaceMember,
    cand: &TypeCand<'_>,
    text: &str,
    out: &mut Vec<Member>,
) {
    let InterfaceMember::Method {
        attrs,
        name: Some(name),
        sig,
        ..
    } = member
    else {
        return;
    };
    let kind = if has_attr(attrs, "get") || has_attr(attrs, "set") {
        10
    } else {
        2
    };
    out.push(Member {
        name: name.to_string(),
        kind,
        detail: format!(
            "{}function {}({}){}",
            attrs_prefix(attrs),
            name,
            format_params(sig, text),
            format_return(sig)
        ),
        is_static: false,
        is_private: has_attr(attrs, "private"),
        declaring: type_key(cand),
    });
}

/// `public var count: int` — the declaration shape minus any
/// initializer (mirrors the hover var formatting).
fn var_detail(var: &VarDef, binding: &VarBinding) -> String {
    let head = if var.is_const { "const" } else { "var" };
    let ty = binding
        .ty
        .as_ref()
        .map_or_else(String::new, |ty| format!(": {}", ty.qualified()));
    format!("{}{} {}{ty}", attrs_prefix(&var.attrs), head, binding.name)
}
