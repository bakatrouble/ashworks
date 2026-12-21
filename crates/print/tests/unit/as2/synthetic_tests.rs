//! Synthesized (hand-built, unnumbered) trees: pseudo-calls, raw
//! text, inline pcode, error placeholders, canonical numeric
//! literals from values, and label/break forms the step-0 AST
//! additions exist for. These forms have no parser source, so
//! the assertions pin the printed text.

use ash_as2::ast::{BinaryOperator, ConstantKind, Document, Expr, ExprKind, StatementKind};
use ash_as2::span::Span;
use ash_print::as2::{PrintOptions, print_document};

fn print(document: &Document) -> String {
    print_document(document, &PrintOptions::default())
}

fn expr_document(kind: ExprKind) -> Document {
    Document {
        statements: vec![ash_as2::ast::Statement::new(
            Span::default(),
            StatementKind::Expr(Expr::new(Span::default(), kind)),
        )],
    }
}

fn stmt_document(kind: StatementKind) -> Document {
    Document {
        statements: vec![ash_as2::ast::Statement::new(Span::default(), kind)],
    }
}

#[test]
fn pseudo_calls_print_verbatim() {
    let document = expr_document(ExprKind::PseudoCall {
        name: "§§pop".to_string(),
        args: vec![Expr::integer(1)],
    });
    assert_eq!(print(&document), "§§pop(1);\n");
    let document = expr_document(ExprKind::PseudoCall {
        name: "§§findproperty".to_string(),
        args: vec![Expr::string("x")],
    });
    assert_eq!(print(&document), "§§findproperty(\"x\");\n");
}

#[test]
fn raw_text_prints_verbatim_with_canonical_semi() {
    let document = Document {
        statements: vec![
            ash_as2::ast::Statement::new(
                Span::default(),
                StatementKind::RawText("generated()".to_string()),
            ),
            ash_as2::ast::Statement::new(
                Span::default(),
                StatementKind::RawText("already();".to_string()),
            ),
            ash_as2::ast::Statement::expr_stmt(Expr::raw_text("opaque()")),
        ],
    };
    assert_eq!(print(&document), "generated();\nalready();\nopaque();\n");
}

#[test]
fn inline_pcode_and_error_print() {
    let document = stmt_document(StatementKind::InlinePCode(" Push 1 ".to_string()));
    assert_eq!(print(&document), "@PCode { Push 1 }\n");
    let document = stmt_document(StatementKind::Error);
    assert_eq!(print(&document), ";\n");
}

#[test]
fn canonical_literals_from_values() {
    let document = Document {
        statements: vec![
            ash_as2::ast::Statement::expr_stmt(Expr::integer(42)),
            ash_as2::ast::Statement::expr_stmt(Expr::float(1.5)),
            ash_as2::ast::Statement::expr_stmt(Expr::float(5.0)),
            ash_as2::ast::Statement::expr_stmt(Expr::new(
                Span::default(),
                ExprKind::Constant(ConstantKind::Integer(ash_as2::ast::IntLit {
                    value: 7,
                    raw: String::new(),
                })),
            )),
        ],
    };
    assert_eq!(print(&document), "42;\n1.5;\n5.0;\n7;\n");
}

#[test]
fn keyword_operators_from_values() {
    // `eq`/`instanceof` reparse; `add` has no lexer keyword
    // (upstream never lexes it), so its spelling is text-pinned.
    let document = expr_document(ExprKind::BinaryOperator(
        BinaryOperator::StringAdd,
        Box::new(Expr::ident("a")),
        Box::new(Expr::ident("b")),
    ));
    assert_eq!(print(&document), "a add b;\n");
    let document = expr_document(ExprKind::BinaryOperator(
        BinaryOperator::StringEqual,
        Box::new(Expr::ident("a")),
        Box::new(Expr::ident("b")),
    ));
    assert_eq!(print(&document), "a eq b;\n");
}

#[test]
fn labels_and_field_helpers() {
    let document = stmt_document(StatementKind::Labeled {
        label: "loop1".to_string(),
        body: Box::new(ash_as2::ast::Statement::new(
            Span::default(),
            StatementKind::Break(Some("loop1".to_string())),
        )),
    });
    assert_eq!(print(&document), "loop1: break loop1;\n");

    let document = expr_document(ExprKind::Field(
        Box::new(Expr::ident("obj")),
        Box::new(Expr::string("prop")),
    ));
    assert_eq!(print(&document), "obj.prop;\n");

    let document = expr_document(ExprKind::Field(
        Box::new(Expr::ident("obj")),
        Box::new(Expr::string("foo bar")),
    ));
    assert_eq!(print(&document), "obj[\"foo bar\"];\n");
}
