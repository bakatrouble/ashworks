//! Synthesized (hand-built, unnumbered) trees: pseudo-calls, raw
//! text, undefined/NaN/decimal literals, raw types, comment
//! statements, and unwrap-through wrappers. These forms have no
//! parser source, so the assertions pin the printed text.

use ash_asc_parser::Symbol;
use ash_asc_parser::ast::{
    BinOp, Expr, ExprKind, FunctionDef, FunctionSig, Package, PackageItem, Program, Selector,
    SelectorKind, Stmt, StmtKind, TypeRef, VarBinding, VarDef,
};
use ash_print::as3::{PrintOptions, print_program};

fn print(program: &Program) -> String {
    print_program(program, &PrintOptions::default())
}

fn expr_stmt(kind: ExprKind) -> Program {
    Program::new(
        vec![],
        vec![Stmt::new(StmtKind::Expr(Expr::spanless(kind)))],
    )
}

#[test]
fn pseudo_calls_print_verbatim() {
    let program = expr_stmt(ExprKind::PseudoCall {
        name: "§§findproperty".to_string(),
        args: vec![Expr::spanless(ExprKind::Ident(Symbol::intern("x")))],
    });
    assert_eq!(print(&program), "§§findproperty(x);\n");
}

#[test]
fn null_cond_and_null_coalesce_print() {
    let program = expr_stmt(ExprKind::Member {
        base: Box::new(Expr::spanless(ExprKind::Ident(Symbol::intern("obj")))),
        selector: Selector::spanless(SelectorKind::NullCond(Box::new(SelectorKind::Name(
            Symbol::intern("prop"),
        )))),
    });
    assert_eq!(print(&program), "obj?.prop;\n");
    let program = expr_stmt(ExprKind::Binary {
        op: BinOp::NullCoalesce,
        left: Box::new(Expr::spanless(ExprKind::Ident(Symbol::intern("a")))),
        right: Box::new(Expr::spanless(ExprKind::Ident(Symbol::intern("b")))),
    });
    assert_eq!(print(&program), "a ?? b;\n");
}

#[test]
fn placeholder_prints_verbatim_with_canonical_semi() {
    let program = Program::new(
        vec![],
        vec![
            Stmt::new(StmtKind::Placeholder("generated()".to_string())),
            Stmt::new(StmtKind::Placeholder("already();".to_string())),
            Stmt::new(StmtKind::Expr(Expr::spanless(ExprKind::Placeholder(
                "opaque()".to_string(),
            )))),
        ],
    );
    assert_eq!(print(&program), "generated();\nalready();\nopaque();\n");
}

#[test]
fn comment_statements_print_verbatim() {
    let program = Program::new(
        vec![],
        vec![Stmt::new(StmtKind::Comment("// note".to_string()))],
    );
    assert_eq!(print(&program), "// note\n");
}

#[test]
fn synthetic_literals_print() {
    let program = Program::new(
        vec![],
        vec![
            Stmt::new(StmtKind::Expr(Expr::spanless(ExprKind::Undefined))),
            Stmt::new(StmtKind::Expr(Expr::spanless(ExprKind::NaN))),
            Stmt::new(StmtKind::Expr(Expr::spanless(ExprKind::DecimalNaN))),
            Stmt::new(StmtKind::Expr(Expr::spanless(ExprKind::Decimal(
                "1.50".to_string(),
            )))),
        ],
    );
    assert_eq!(print(&program), "undefined;\nNaN;\nNaN;\n1.50;\n");
}

#[test]
fn wrappers_unwrap_to_inner() {
    let inner = || Expr::spanless(ExprKind::Ident(Symbol::intern("x")));
    let program = Program::new(
        vec![],
        vec![
            Stmt::new(StmtKind::Expr(Expr::spanless(ExprKind::Box(Box::new(
                inner(),
            ))))),
            Stmt::new(StmtKind::Expr(Expr::spanless(ExprKind::ToObject(
                Box::new(inner()),
            )))),
            Stmt::new(StmtKind::Expr(Expr::spanless(ExprKind::Coerce {
                expr: Box::new(inner()),
                target: TypeRef::simple_spanless("int"),
            }))),
        ],
    );
    assert_eq!(print(&program), "x;\nx;\nx;\n");
}

#[test]
fn raw_type_text_prints_verbatim() {
    let def = VarDef::new(
        false,
        vec![
            VarBinding::new(Symbol::intern("v"))
                .with_type(Some(TypeRef::raw_spanless("Vector.<*>"))),
        ],
    );
    let program = Program::new(vec![], vec![Stmt::new(StmtKind::Var(def))]);
    assert_eq!(print(&program), "var v: Vector.<*>;\n");
}

#[test]
fn hand_built_program_prints_without_trivia() {
    let getter = FunctionDef::new_getter(
        Symbol::intern("size"),
        FunctionSig::new(vec![], Some(TypeRef::simple_spanless("int"))),
    )
    .with_statements(vec![Stmt::new(StmtKind::Return {
        expr: Some(Expr::spanless(ExprKind::Number("0".to_string()))),
        span: ash_asc_parser::lexer::Span::ZERO,
    })]);
    let program = Program::new(
        vec![Package::new(
            Some(Symbol::intern("demo")),
            vec![PackageItem::Stmt(Box::new(Stmt::new(StmtKind::Function(
                getter,
            ))))],
        )],
        vec![],
    );
    assert_eq!(
        print(&program),
        "package demo {\n    function get size(): int {\n        return 0;\n    }\n}\n"
    );
}

#[test]
fn binary_def_statements_print_nothing() {
    let program = Program::new(
        vec![],
        vec![
            Stmt::new(StmtKind::BinaryDef(ash_asc_parser::ast::BinaryDef::Program)),
            Stmt::new(StmtKind::Expr(Expr::spanless(ExprKind::Null))),
        ],
    );
    assert_eq!(print(&program), "null;\n");
}
