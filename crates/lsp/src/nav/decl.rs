//! Declaration-by-name-span lookup and signature rendering
//! for hover (see `super`): find the AST declaration whose
//! name token a resolver hit points at, and format it.

use ash_asc_parser::ast::{
    ClassDef, FunctionDef, FunctionSig, InterfaceDef, InterfaceMember, PackageItem, Param, Program,
    Stmt, StmtKind, VarBinding, VarDef,
};
use ash_asc_semantics::semantics::SymbolHit;

use super::child_stmts;
use super::format::{
    attrs_prefix, format_class, format_function, format_interface, format_param, format_params,
    format_return, source_slice,
};

/// Signature text from the AST declaration whose name span equals
/// the hit's span, formatted from its real fields (defaults and
/// initializers are sliced from the source text). `None` when no
/// declaration carries that name span.
pub(super) fn declaration_text(program: &Program, text: &str, hit: &SymbolHit) -> Option<String> {
    let span = hit.span;
    find_decl(program, span).map(|decl| match decl {
        Decl::Function(f) => format_function(f, text),
        Decl::Class(c) => format_class(c),
        Decl::Interface(i) => format_interface(i),
        Decl::Method { attrs, name, sig } => {
            format!(
                "{}function {}({}){}",
                attrs_prefix(attrs),
                name,
                format_params(sig, text),
                format_return(sig)
            )
        }
        Decl::Var(v, b) => {
            let head = if v.is_const { "const" } else { "var" };
            let ty =
                b.ty.as_ref()
                    .map_or_else(String::new, |t| format!(": {}", t.qualified()));
            let init = b
                .init
                .as_ref()
                .and_then(|e| source_slice(text, e.span))
                .map_or_else(String::new, |s| format!(" = {s}"));
            format!("{}{} {}{ty}{init}", attrs_prefix(&v.attrs), head, b.name)
        }
        Decl::Param(p) => format_param(p, text),
        Decl::Namespace(attrs, name) => {
            format!("{attrs}namespace {name}", attrs = attrs_prefix(attrs))
        }
    })
}

/// A declaration found by its name-token span.
pub(super) enum Decl<'a> {
    Function(&'a FunctionDef),
    Class(&'a ClassDef),
    Interface(&'a InterfaceDef),
    Method {
        attrs: &'a ash_asc_parser::ast::Attrs,
        name: &'a str,
        sig: &'a FunctionSig,
    },
    Var(&'a VarDef, &'a VarBinding),
    Param(&'a Param),
    Namespace(&'a ash_asc_parser::ast::Attrs, &'a str),
}

/// Find the declaration whose name span is `span`, descending
/// statement nesting (package items, blocks, bodies, members).
/// Expression-nested declarations are not descended into.
pub(super) fn find_decl(program: &Program, span: ash_asc_parser::lexer::Span) -> Option<Decl<'_>> {
    for package in &program.packages {
        for item in &package.items {
            if let PackageItem::Stmt(stmt) = item
                && let Some(found) = find_decl_in_stmt(stmt, span)
            {
                return Some(found);
            }
        }
    }
    program
        .statements
        .iter()
        .find_map(|stmt| find_decl_in_stmt(stmt, span))
}

fn find_decl_in_stmt(stmt: &Stmt, span: ash_asc_parser::lexer::Span) -> Option<Decl<'_>> {
    match &stmt.kind {
        StmtKind::Class(c) if c.name_span == Some(span) => return Some(Decl::Class(c)),
        StmtKind::Interface(i) if i.name_span == Some(span) => return Some(Decl::Interface(i)),
        StmtKind::Function(f) => {
            if f.name_span == Some(span) {
                return Some(Decl::Function(f));
            }
            if let Some(p) = f.sig.params.iter().find(|p| p.span == span) {
                return Some(Decl::Param(p));
            }
        }
        StmtKind::Var(v) => {
            if let Some(b) = v.bindings.iter().find(|b| b.span == span) {
                return Some(Decl::Var(v, b));
            }
        }
        StmtKind::NamespaceDef {
            attrs,
            name,
            name_span,
            ..
        } if *name_span == Some(span) => {
            return Some(Decl::Namespace(attrs, name));
        }
        StmtKind::Interface(i) => {
            for m in &i.members {
                if let InterfaceMember::Method {
                    attrs,
                    name: Some(name),
                    name_span: Some(name_span),
                    sig,
                    ..
                } = m
                    && *name_span == span
                {
                    return Some(Decl::Method { attrs, name, sig });
                }
                if let InterfaceMember::Method { sig, .. } = m
                    && let Some(p) = sig.params.iter().find(|p| p.span == span)
                {
                    return Some(Decl::Param(p));
                }
            }
        }
        _ => {}
    }
    for child in child_stmts(stmt) {
        if let Some(found) = find_decl_in_stmt(child, span) {
            return Some(found);
        }
    }
    None
}
