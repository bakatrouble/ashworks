//! Fragment rendering for generated MXML units: structured
//! fragments print through `ash-ast` + `ash-print`; carrier text
//! (already-rendered source fragments) passes through verbatim.
//! Fragments are plain strings: callers assemble lines and the
//! shared `Emitter` owns line counting and mappings.

use ash_ast::as3::ast::{Expr, Program, Stmt};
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
