//! Fragment rendering for generated MXML units: structured
//! fragments print through `ash-ast` + `ash-print`; carrier text
//! (already-rendered source fragments) passes through verbatim.
//! Fragments are plain strings: callers assemble lines and the
//! shared `Emitter` owns line counting and mappings.

use ash_ast::as3::ast::{
    Attrs, Expr, ExprKind, FunctionDef, FunctionSig, MetaData, MetaItem, Param, Program, Stmt,
    StmtKind, TypeRef, VarBinding, VarDef,
};

use super::SupportDef;
use ash_ids::Symbol;
use ash_print::as3::{PrintOptions, print_program};

/// One rendered AS3 fragment (a line, an expression, a literal).
pub(crate) type Frag = String;

/// Options for fragment printing: match the legacy genco shapes
/// (space after the type colon, brace on its own line, unindented
/// package contents, effectively unbounded width — the genco
/// emitter never wrapped a logical line).
fn print_options() -> PrintOptions {
    PrintOptions {
        indent_package_contents: false,
        open_brace_new_line: true,
        insert_space_after_type_colon: true,
        insert_spaces: false,
        max_width: 1_000_000,
        ..PrintOptions::default()
    }
}

/// Print one statement as a fragment (no trailing newline).
fn print_stmt(stmt: Stmt) -> String {
    let program = Program::new(Vec::new(), vec![stmt]);
    print_program(&program, &print_options())
        .trim_end_matches('\n')
        .to_string()
}

/// Print one expression as a fragment.
fn print_expr(expr: Expr) -> String {
    print_stmt(Stmt::new(ash_ast::as3::ast::StmtKind::Expr(expr)))
        .trim_end_matches(';')
        .to_string()
}

/// A double-quoted AS3 string literal fragment (canonical
/// escaping via the AST printer; the decoded value is preserved).
pub(crate) fn quoted(value: &str) -> Frag {
    print_expr(Expr::string(value.to_string()))
}

/// Raw source fragment (already-rendered carrier text such as
/// value fragments and user script lines): emitted verbatim.
pub(crate) fn raw(text: &str) -> Frag {
    text.to_string()
}

/// Join fragments with a separator between items.
pub(crate) fn join_tokens(parts: &[Frag], sep: &str) -> Frag {
    parts.join(sep)
}

/// `[a, b, c]` array-literal fragment from sub-fragments.
pub(crate) fn array_tokens(parts: &[Frag]) -> Frag {
    format!("[{}]", join_tokens(parts, ", "))
}

/// `item` prefixed with its manual leading indentation (fragment
/// prints run at indentation level zero).
pub(crate) fn indented(indent: &str, text: impl AsRef<str>) -> Frag {
    format!("{indent}{}", text.as_ref())
}

/// Opening-brace line fragment at the given manual indent.
pub(crate) fn open_brace(indent: &str) -> Frag {
    format!("{indent}{{")
}

/// Closing-brace line fragment at the given manual indent.
pub(crate) fn close_brace(indent: &str) -> Frag {
    format!("{indent}}}")
}

/// Punctuation-only line fragment (`},`, `};`, `)`, `];`, …) at
/// the given manual indent.
pub(crate) fn punct_line(indent: &str, text: &str) -> Frag {
    format!("{indent}{text}")
}

/// Doc-comment block fragment: the exact literal lines joined by
/// newlines.
pub(crate) fn doc_block(lines: &[&str]) -> Frag {
    lines.join("\n")
}

/// `import {path};` fragment via an AST import directive.
pub(crate) fn import_line(path: &str) -> Frag {
    use ash_ast::as3::ast::{Import, ImportPath};
    print_stmt(Stmt::new(StmtKind::Import(Import::new(ImportPath::parse(
        path,
    )))))
}

/// Render an empty-body function on one line (`{modifiers}
/// function {name}() {}`).
pub(crate) fn empty_function_line(modifiers: &str, name: &str) -> Frag {
    let def = FunctionDef::new(Some(Symbol::intern(name)), FunctionSig::new(vec![], None))
        .with_attrs(attrs_of(modifiers))
        .with_body(vec![]);
    let program = Program::new(Vec::new(), vec![Stmt::new(StmtKind::Function(def))]);
    let mut options = print_options();
    options.collapse_empty_blocks = true;
    options.open_brace_new_line = false;
    print_program(&program, &options)
        .trim_end_matches('\n')
        .to_string()
}

/// `result[{idx}] = new {callee}(this,` head-line fragment (the
/// call stays open across continuation lines).
pub(crate) fn binding_head(indent: &str, callee: &str, idx: usize) -> Frag {
    format!("{indent}result[{idx}] = new {callee}(this,")
}

/// Modifier words (`"private static"`, `"mx_internal"`, …) as
/// AST attrs (printed in source order).
fn attrs_of(modifiers: &str) -> Attrs {
    Attrs::from_words(
        modifiers
            .split_whitespace()
            .map(Symbol::intern)
            .collect::<Vec<_>>(),
    )
}

/// Variable declaration fragment (`{modifiers} var {name}[: {ty}]
/// [= {init}];`). `init` is a raw expression fragment, printed
/// verbatim through a raw-text expr node.
pub(crate) fn var_tokens(
    modifiers: &str,
    name: &str,
    ty: Option<&str>,
    init: Option<&str>,
) -> Frag {
    let binding = VarBinding::new(Symbol::intern(name))
        .with_type(ty.map(TypeRef::from_printed_spanless))
        .with_init(init.map(|text| Expr::spanless(ExprKind::RawText(text.to_string()))));
    print_stmt(Stmt::new(StmtKind::Var(
        VarDef::new(false, vec![binding]).with_attrs(attrs_of(modifiers)),
    )))
}

/// Variable declaration fragment with a built initializer fragment
/// (instead of a raw text slice).
pub(crate) fn var_tokens_expr(
    modifiers: &str,
    name: &str,
    ty: Option<&str>,
    init: Option<&str>,
) -> Frag {
    var_tokens(modifiers, name, ty, init)
}

/// Variable declaration fragment carrying one metadata tag
/// (`[{meta}({k}={v}, …)] {modifiers} var {name}: {ty};` across
/// two lines: tag line, then the declaration).
pub(crate) fn meta_var_line(
    modifiers: &str,
    name: &str,
    ty: &str,
    meta_name: &str,
    meta_items: &[(String, String)],
) -> Frag {
    let metadata = vec![MetaData::new(
        Symbol::intern(meta_name),
        meta_items
            .iter()
            .map(|(key, value)| MetaItem::key_value(Symbol::intern(key), value.clone()))
            .collect(),
    )];
    let binding =
        VarBinding::new(Symbol::intern(name)).with_type(Some(TypeRef::from_printed_spanless(ty)));
    print_stmt(Stmt::new(StmtKind::Var(
        VarDef::new(false, vec![binding])
            .with_attrs(attrs_of(modifiers))
            .with_metadata(metadata),
    )))
}

/// Bodyless signature fragment (`{modifiers} function {name}({params})
/// [: {ret}]`, no terminating semicolon — the caller owns the
/// following brace/body lines). A `get `/`set ` name prefix prints
/// the accessor form.
pub(crate) fn signature_tokens(
    modifiers: &str,
    name: &str,
    params: &[(&str, Option<&str>)],
    ret: Option<&str>,
) -> Frag {
    let sig = FunctionSig::new(
        params
            .iter()
            .map(|(param_name, ty)| {
                Param::new(Symbol::intern(param_name))
                    .with_type(ty.map(TypeRef::from_printed_spanless))
            })
            .collect(),
        ret.map(TypeRef::from_printed_spanless),
    );
    let def = if let Some(rest) = name.strip_prefix("get ") {
        FunctionDef::new_getter(Symbol::intern(rest), sig)
    } else if let Some(rest) = name.strip_prefix("set ") {
        FunctionDef::new_setter(Symbol::intern(rest), sig)
    } else {
        FunctionDef::new(Some(Symbol::intern(name)), sig)
    }
    .with_attrs(attrs_of(modifiers));
    print_stmt(Stmt::new(StmtKind::Function(def)))
        .trim_end_matches(';')
        .to_string()
}

/// Render one supporting-function definition (`private function
/// {name}(): {ret}` + braced body lines). Body fragments are
/// single lines rendered verbatim, one tab per line (the legacy
/// item indent); the signature prints through the AST.
pub(crate) fn support_def_lines(def: &SupportDef) -> Vec<String> {
    let mut lines = vec![
        signature_tokens("private", &def.name, &[], Some(&def.ret)),
        "{".to_string(),
    ];
    for frag in &def.body {
        for line in frag.split('\n') {
            lines.push(format!("\t{line}"));
        }
    }
    lines.push("}".to_string());
    lines
}
