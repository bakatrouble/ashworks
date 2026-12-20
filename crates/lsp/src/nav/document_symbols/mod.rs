//! `textDocument/documentSymbol` for ActionScript documents:
//! the declaration outline of one file.
//!
//! This is a pure AST enumeration — no resolver is built (unlike
//! hover/definition/references): the document is parsed with
//! `ash_asc_parser::parser::parse_all`, and declarations are
//! collected by a statement-level walk. Two result shapes exist
//! (the caller picks from the client's
//! `hierarchicalDocumentSymbolSupport` capability):
//!
//! - hierarchical `DocumentSymbol[]`: `name`, `kind`, `range`,
//!   `selectionRange`, optional `detail`, optional `children`;
//! - flat `SymbolInformation[]`: depth-first order, `location`
//!   carries the selection (name) range, and `containerName` is
//!   the immediate parent symbol's name when there is one.
//!
//! Nesting rule: packages produce no symbol (their declarations
//! are top-level, as are script-level statements); class members
//! nest under their class and interface methods under their
//! interface; declarations inside a function body (locals,
//! nested named functions/classes/interfaces/namespaces,
//! reachable through statement nesting) nest under that
//! function. Parameters, `catch` variables, `for`/`for-in`
//! bindings, imports, and expression-nested declarations
//! (function literals) produce no symbols; interface
//! initializer blocks produce none either.
//!
//! Range rule: `range` starts at the declaration keyword and
//! ends at the declaration's last token. The frontend's
//! declaration spans carry only the keyword token, so ends are
//! derived (see [`ranges`]): the closing-brace token (matched
//! over the real token stream, so braces in strings/comments/
//! regexes do not count) for class/interface bodies,
//! `close_span` for function bodies, and the signature/binding
//! spans otherwise. `selectionRange` is the name token. When a
//! brace end cannot be found (not expected for a parseable
//! document) the range falls back to ending at the selection.
//!
//! Kinds: class 5, method 6, property 7 (get/set), field 8
//! (`var` class member), constructor 9 (direct class member
//! named as the class), interface 11, function 12 (top-level or
//! nested), variable 13, constant 14, namespace 3. `detail` is
//! the inheritance summary for class/interface, the return
//! type (`": T"`) for functions/methods, and the declared type
//! for variables/constants; it is omitted when empty.
//!
//! Unparseable, MXML/other-kind, and unknown documents answer
//! `null` (the hover/references convention); a parseable
//! document with no declarations answers `[]`.
//!
//! `workspace/symbol` (see [`workspace_symbols`]) reuses the
//! same per-document collection: the flat form of every open
//! `.as` document, filtered by query.

use ash_asc_parser::ast::{
    ClassDef, FunctionDef, InterfaceDef, InterfaceMember, PackageItem, Program, Stmt, StmtKind,
    VarBinding, VarDef,
};
use ash_asc_parser::lexer::{Token, TokenKind};
use serde_json::{Value, json};

use crate::documents::{Document, DocumentKind, DocumentStore};
use crate::positions::PositionEncoding;

use super::format::format_return;

use ranges::{bases_detail, brace_end, flatten, nonempty, sig_end, symbol, var_end};

pub(crate) mod ranges;

/// `textDocument/documentSymbol` result for one document:
/// hierarchical when `hierarchical` is set, flat otherwise;
/// `None` (answered `null`) for non-ActionScript documents and
/// documents that do not parse.
pub(crate) fn document_symbols(
    doc: &Document,
    hierarchical: bool,
    encoding: PositionEncoding,
) -> Option<Value> {
    let symbols = collect(doc, encoding)?;
    if hierarchical {
        Some(json!(symbols))
    } else {
        let mut flat = Vec::new();
        flatten(&symbols, &doc.uri, None, &mut flat);
        Some(Value::Array(flat))
    }
}

/// The hierarchical symbols of one document, or `None` for
/// non-ActionScript documents and documents that do not parse.
/// Shared by `documentSymbol` and `workspace/symbol`.
fn collect(doc: &Document, encoding: PositionEncoding) -> Option<Vec<Value>> {
    if doc.kind() != DocumentKind::ActionScript {
        return None;
    }
    let program = ash_asc_parser::parser::parse_all(&doc.text).ok()?;
    let tokens = ash_asc_parser::lexer::tokenize_all(&doc.text).0;
    Some(top_level(&program, &doc.text, &tokens, encoding))
}

/// `workspace/symbol` over every open document: flat
/// `SymbolInformation[]` for the symbols whose name contains
/// `query` (case-insensitive substring, used verbatim — never
/// trimmed; the empty query matches every name), ordered by
/// document URI then selection offset. Non-ActionScript and
/// unparseable documents contribute nothing; on-disk discovery
/// is out of scope.
pub(crate) fn workspace_symbols(
    docs: &DocumentStore,
    query: &str,
    encoding: PositionEncoding,
) -> Vec<Value> {
    let lowered = query.to_lowercase();
    let mut out = Vec::new();
    for doc in docs.values() {
        if let Some(symbols) = collect(doc, encoding) {
            let mut flat = Vec::new();
            flatten(&symbols, &doc.uri, None, &mut flat);
            out.extend(flat.into_iter().filter(|entry| {
                entry["name"]
                    .as_str()
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(lowered.as_str())
            }));
        }
    }
    out.sort_by_key(|entry| {
        (
            entry["location"]["uri"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            entry["location"]["range"]["start"]["line"]
                .as_i64()
                .unwrap_or(0),
            entry["location"]["range"]["start"]["character"]
                .as_i64()
                .unwrap_or(0),
        )
    });
    out
}

/// Where a declaration sits, for kind mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ctx {
    /// Package level or script level.
    Top,
    /// A direct class member.
    ClassBody,
    /// Inside a function body.
    Body,
}

/// Package-level (and script-level) declarations, in source
/// order.
fn top_level(
    program: &Program,
    text: &str,
    tokens: &[Token],
    encoding: PositionEncoding,
) -> Vec<Value> {
    let mut out = Vec::new();
    for package in &program.packages {
        for item in &package.items {
            if let PackageItem::Stmt(stmt) = item {
                collect_stmt(stmt, Ctx::Top, None, text, tokens, encoding, &mut out);
            }
        }
    }
    for stmt in &program.statements {
        collect_stmt(stmt, Ctx::Top, None, text, tokens, encoding, &mut out);
    }
    out
}

/// Collect the symbol(s) for one statement into `out`,
/// descending statement nesting for non-declaration statements.
/// `class_name` names the enclosing class for direct members
/// (constructor detection); it is `None` everywhere else.
fn collect_stmt(
    stmt: &Stmt,
    ctx: Ctx,
    class_name: Option<&str>,
    text: &str,
    tokens: &[Token],
    encoding: PositionEncoding,
    out: &mut Vec<Value>,
) {
    match &stmt.kind {
        StmtKind::Class(class) => out.push(class_symbol(class, text, tokens, encoding)),
        StmtKind::Interface(interface) => {
            out.push(interface_symbol(interface, text, tokens, encoding));
        }
        StmtKind::Function(function) => {
            if let Some(symbol) = function_symbol(function, ctx, class_name, text, tokens, encoding)
            {
                out.push(symbol);
            }
        }
        StmtKind::Var(var) => {
            for binding in &var.bindings {
                out.push(var_symbol(var, binding, ctx, text, encoding));
            }
        }
        StmtKind::NamespaceDef {
            name,
            name_span,
            value,
            span,
            ..
        } => {
            let selection = name_span.unwrap_or(*span);
            let start = ranges::keyword_before(tokens, &TokenKind::KwNamespace, selection.offset)
                .unwrap_or(selection.offset);
            let end = value.as_ref().map_or(selection.end(), |v| v.span.end());
            out.push(symbol(
                text,
                name,
                3,
                (start, end),
                selection,
                None,
                &[],
                encoding,
            ));
        }
        _ => {
            for child in super::child_stmts(stmt) {
                collect_stmt(child, ctx, None, text, tokens, encoding, out);
            }
        }
    }
}

fn class_symbol(
    class: &ClassDef,
    text: &str,
    tokens: &[Token],
    encoding: PositionEncoding,
) -> Value {
    let mut children = Vec::new();
    for member in &class.members {
        collect_stmt(
            member,
            Ctx::ClassBody,
            Some(&class.name),
            text,
            tokens,
            encoding,
            &mut children,
        );
    }
    let selection = class.name_span.unwrap_or(class.span);
    symbol(
        text,
        &class.name,
        5,
        (
            class.span.offset,
            brace_end(tokens, class.span.offset).unwrap_or(selection.end()),
        ),
        selection,
        ranges::inheritance_detail(class.base.as_ref(), &class.interfaces),
        &children,
        encoding,
    )
}

fn interface_symbol(
    interface: &InterfaceDef,
    text: &str,
    tokens: &[Token],
    encoding: PositionEncoding,
) -> Value {
    let mut children = Vec::new();
    for member in &interface.members {
        let InterfaceMember::Method {
            attrs,
            name: Some(name),
            name_span,
            sig,
            ..
        } = member
        else {
            continue;
        };
        let selection = name_span.unwrap_or(interface.span);
        let start = ranges::keyword_before(tokens, &TokenKind::KwFunction, selection.offset)
            .unwrap_or(selection.offset);
        // The parser records interface accessors as `get`/`set`
        // entries in the method attrs (see `parse_interface`).
        let kind = if attrs.has_modifier(ash_asc_parser::ast::Modifiers::GET)
            || attrs.has_modifier(ash_asc_parser::ast::Modifiers::SET)
        {
            7
        } else {
            6
        };
        children.push(symbol(
            text,
            name,
            kind,
            (start, sig_end(sig, *name_span)),
            selection,
            nonempty(format_return(sig)),
            &[],
            encoding,
        ));
    }
    let selection = interface.name_span.unwrap_or(interface.span);
    symbol(
        text,
        &interface.name,
        11,
        (
            interface.span.offset,
            brace_end(tokens, interface.span.offset).unwrap_or(selection.end()),
        ),
        selection,
        bases_detail(&interface.bases),
        &children,
        encoding,
    )
}

fn function_symbol(
    function: &FunctionDef,
    ctx: Ctx,
    class_name: Option<&str>,
    text: &str,
    tokens: &[Token],
    encoding: PositionEncoding,
) -> Option<Value> {
    let name = function.name.as_deref()?;
    let kind = if function.is_getter || function.is_setter {
        7
    } else if ctx == Ctx::ClassBody && class_name == Some(name) {
        9
    } else if ctx == Ctx::ClassBody {
        6
    } else {
        12
    };
    let mut children = Vec::new();
    if let Some(body) = &function.body {
        for stmt in body {
            collect_stmt(stmt, Ctx::Body, None, text, tokens, encoding, &mut children);
        }
    }
    let selection = function.name_span.unwrap_or(function.span);
    let end = function.close_span.map_or_else(
        || sig_end(&function.sig, function.name_span),
        |close| close.end(),
    );
    Some(symbol(
        text,
        name,
        kind,
        (function.span.offset, end),
        selection,
        nonempty(format_return(&function.sig)),
        &children,
        encoding,
    ))
}

fn var_symbol(
    var: &VarDef,
    binding: &VarBinding,
    ctx: Ctx,
    text: &str,
    encoding: PositionEncoding,
) -> Value {
    let kind = if var.is_const {
        14
    } else if ctx == Ctx::ClassBody {
        8
    } else {
        13
    };
    let detail = binding
        .ty
        .as_ref()
        .map(|ty| format!(": {}", ty.qualified()));
    symbol(
        text,
        &binding.name,
        kind,
        (var.span.offset, var_end(var)),
        binding.span,
        detail,
        &[],
        encoding,
    )
}
