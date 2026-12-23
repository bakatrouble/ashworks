//! Synthesized-only AST forms (decompiler-emitted constructs the
//! parser never produces): pseudo-calls, opaque raw text, the
//! `undefined`/`NaN`/decimal literals, raw type text, and comment
//! statements. These tests pin the step-0 surface: nodes hand-build
//! with zero spans, visits descend pseudo-call args, and numbering
//! assigns ids in pre-order — while parsed source stays free of
//! every form here.

use ash_asc_parser::Symbol;
use ash_asc_parser::ast::{
    Case, Catch, ClassDef, Expr, ExprKind, FunctionDef, FunctionSig, ImportPath, InterfaceDef,
    InterfaceMember, Package, PackageItem, Param, Program, Qualified, Selector, SelectorKind, Stmt,
    StmtKind, TypeKind, TypeRef, UNNUMBERED_NODE, VarBinding, VarDef,
};
use ash_asc_parser::lexer::Span;
use ash_asc_parser::visit::Visit;

fn span() -> Span {
    Span::default()
}

#[derive(Default)]
struct Counter {
    exprs: usize,
    idents: Vec<Symbol>,
    pseudo_names: Vec<String>,
}

impl<'ast> Visit<'ast> for Counter {
    fn visit_expr(&mut self, node: &'ast Expr) {
        self.exprs += 1;
        match &node.kind {
            ExprKind::Ident(name) => self.idents.push(*name),
            ExprKind::PseudoCall { name, .. } => self.pseudo_names.push(name.clone()),
            _ => {}
        }
        ash_asc_parser::visit::walk_expr(self, node);
    }
}

#[test]
fn pseudo_calls_literals_and_placeholder_hand_build_visit_and_number() {
    let pseudo = Expr::new(
        ExprKind::PseudoCall {
            name: "§§findproperty".to_string(),
            args: vec![
                Expr::new(ExprKind::Ident(Symbol::intern("x")), span()),
                Expr::new(ExprKind::Undefined, span()),
                Expr::new(ExprKind::NaN, span()),
                Expr::new(ExprKind::DecimalNaN, span()),
                Expr::new(ExprKind::Decimal("1.50".to_string()), span()),
                Expr::new(ExprKind::Placeholder("opaque()".to_string()), span()),
            ],
        },
        span(),
    );
    let mut program = Program {
        id: UNNUMBERED_NODE,
        packages: Vec::new(),
        statements: vec![
            Stmt::new(StmtKind::Expr(pseudo)),
            Stmt::new(StmtKind::Placeholder("generated();".to_string())),
            Stmt::new(StmtKind::Comment("// trailing note".to_string())),
        ],
        span: span(),
    };
    assert_eq!(program.id, UNNUMBERED_NODE, "hand-built root unnumbered");

    let mut counter = Counter::default();
    counter.visit_program(&program);
    // Outer pseudo-call expr + 6 args; placeholder/comment statements are leaves.
    assert_eq!(counter.exprs, 7);
    assert_eq!(counter.idents, vec![Symbol::intern("x")]);
    assert_eq!(counter.pseudo_names, vec!["§§findproperty".to_string()]);

    ash_asc_parser::number_nodes(&mut program);
    assert_ne!(program.id, UNNUMBERED_NODE, "numbering reaches the root");
    let StmtKind::Expr(call) = &program.statements[0].kind else {
        panic!("expected expr statement");
    };
    let ExprKind::PseudoCall { args, .. } = &call.kind else {
        panic!("expected pseudo-call");
    };
    assert!(call.id.get() < args[0].id.get(), "pre-order: parent first");
    assert!(
        args.iter().all(|a| a.id != UNNUMBERED_NODE),
        "every pseudo-call arg numbered"
    );
}

#[test]
fn loop_labels_parse_and_hand_build() {
    // Decompiler `loopN` labels ride the ordinary labeled-statement
    // surface: parsed labels keep their targets, hand-built labels
    // visit the same way.
    let parsed =
        ash_asc_parser::parser::parse("loop7: while (true) { break loop7; continue loop7; }")
            .expect("labeled loop parses");
    let StmtKind::Labeled { label, body } = &parsed.statements[0].kind else {
        panic!("expected labeled statement");
    };
    assert_eq!(label.as_str(), "loop7");
    let StmtKind::While { body: block, .. } = &body.kind else {
        panic!("expected while body");
    };
    let StmtKind::Block(stmts) = &block.kind else {
        panic!("expected block");
    };
    assert!(matches!(
        &stmts[0].kind,
        StmtKind::Break { label: Some(l), .. } if l.as_str() == "loop7"
    ));
    assert!(matches!(
        &stmts[1].kind,
        StmtKind::Continue { label: Some(l), .. } if l.as_str() == "loop7"
    ));

    let hand = Stmt::new(StmtKind::Labeled {
        label: Symbol::intern("loop3"),
        body: Box::new(Stmt::new(StmtKind::Break {
            label: Some(Symbol::intern("loop3")),
            span: span(),
        })),
    });
    let mut program = Program {
        id: UNNUMBERED_NODE,
        packages: Vec::new(),
        statements: vec![hand],
        span: span(),
    };
    ash_asc_parser::number_nodes(&mut program);
    let StmtKind::Labeled { body, .. } = &program.statements[0].kind else {
        panic!("expected labeled statement");
    };
    assert_ne!(body.id, UNNUMBERED_NODE, "labeled body numbered");
}

#[test]
fn raw_type_text_prints_verbatim_and_parser_never_emits_it() {
    let raw = TypeRef::raw("ns::[computed].T", span());
    assert!(matches!(raw.kind, TypeKind::Raw(_)));
    assert_eq!(raw.qualified(), "ns::[computed].T");
    assert_eq!(raw.head(), "ns::[computed].T");
    assert_eq!(raw.printed(), "ns::[computed].T");
    let nullable = TypeRef {
        nullable: true,
        ..raw.clone()
    };
    assert_eq!(nullable.printed(), "ns::[computed].T?");

    // Typeless annotation (`x` with no `: T`) stays `None`; a parsed
    // annotation is structured, never Raw.
    let parsed = ash_asc_parser::parser::parse("var x; var y:int;").expect("vars parse");
    let StmtKind::Var(first) = &parsed.statements[0].kind else {
        panic!("expected var");
    };
    let StmtKind::Var(second) = &parsed.statements[1].kind else {
        panic!("expected var");
    };
    assert!(first.bindings[0].ty.is_none());
    assert!(matches!(
        second.bindings[0].ty.as_ref().map(|t| &t.kind),
        Some(TypeKind::Named(_))
    ));

    // A hand-built raw-typed binding numbers and visits cleanly.
    let def = VarDef {
        id: UNNUMBERED_NODE,
        attrs: ash_asc_parser::ast::Attrs::default(),
        metadata: Vec::new(),
        is_const: false,
        bindings: vec![VarBinding {
            id: UNNUMBERED_NODE,
            name: Symbol::intern("v"),
            span: span(),
            ty: Some(TypeRef::raw("Vector.<*>", span())),
            init: None,
        }],
        span: span(),
    };
    let mut program = Program {
        id: UNNUMBERED_NODE,
        packages: Vec::new(),
        statements: vec![Stmt::new(StmtKind::Var(def))],
        span: span(),
    };
    ash_asc_parser::number_nodes(&mut program);
    let StmtKind::Var(def) = &program.statements[0].kind else {
        panic!("expected var");
    };
    assert_ne!(def.id, UNNUMBERED_NODE);
    assert_ne!(def.bindings[0].id, UNNUMBERED_NODE);
}

#[test]
fn spanless_builders_hand_build_a_numberable_program() {
    // The full hand-build surface: no caller invents a dummy span.
    fn hand_program() -> Program {
        let member = Stmt::new(StmtKind::Function(
            FunctionDef::new_getter(
                Symbol::intern("size"),
                FunctionSig::new(
                    vec![Param::new(Symbol::intern("ignored"))],
                    Some(TypeRef::simple_spanless("int")),
                ),
            )
            .with_statements(vec![Stmt::new(StmtKind::Return {
                expr: Some(Expr::spanless(ExprKind::Number("0".to_string()))),
                span: Span::ZERO,
            })]),
        ));
        let class = ClassDef::new(Symbol::intern("Widget"), vec![member])
            .with_interfaces(vec![TypeRef::simple_spanless("Worker")]);
        let var = VarDef::new(
            false,
            vec![
                VarBinding::new(Symbol::intern("count"))
                    .with_type(Some(TypeRef::simple_spanless("int")))
                    .with_init(Some(Expr::spanless(ExprKind::Number("1".to_string())))),
            ],
        );
        let iface = InterfaceDef::new(
            Symbol::intern("Worker"),
            vec![
                InterfaceMember::getter(
                    Symbol::intern("size"),
                    FunctionSig::new(vec![], Some(TypeRef::simple_spanless("int"))),
                ),
                InterfaceMember::setter(
                    Symbol::intern("size"),
                    FunctionSig::new(
                        vec![Param::new(Symbol::intern("v"))],
                        Some(TypeRef::void_spanless()),
                    ),
                ),
            ],
        );
        let qualified = Qualified::attr(Symbol::intern("id"));
        let selector = Selector::spanless(SelectorKind::Qualified(qualified));
        let call = Expr::spanless(ExprKind::Call {
            callee: Box::new(Expr::spanless(ExprKind::Ident(Symbol::intern("run")))),
            args: vec![Expr::spanless(ExprKind::Member {
                base: Box::new(Expr::spanless(ExprKind::This)),
                selector,
            })],
        });
        let case = Case::new(Some(call), vec![]);
        assert_eq!(case.id, UNNUMBERED_NODE);
        let catch = Catch::new(
            Param::new(Symbol::intern("e")),
            Box::new(Stmt::new(StmtKind::Block(vec![]))),
        );
        assert_eq!(catch.id, UNNUMBERED_NODE);
        let switch = Stmt::new(StmtKind::Switch {
            scrutinee: Expr::spanless(ExprKind::Number("1".to_string())),
            cases: vec![case],
        });
        Program::new(
            vec![Package::new(
                Some(Symbol::intern("demo")),
                vec![
                    PackageItem::Import(ash_asc_parser::ast::Import::new(ImportPath::parse(
                        "flash.utils.ByteArray",
                    ))),
                    PackageItem::Stmt(Box::new(Stmt::new(StmtKind::Class(class)))),
                    PackageItem::Stmt(Box::new(Stmt::new(StmtKind::Var(var)))),
                    PackageItem::Stmt(Box::new(Stmt::new(StmtKind::Interface(iface)))),
                ],
            )],
            vec![switch],
        )
    }

    let mut program = hand_program();
    let twin = hand_program();
    assert_eq!(program, twin, "ids are identity, not content");

    let mut counter = Counter::default();
    counter.visit_program(&program);
    assert_eq!(counter.idents, vec![Symbol::intern("run")]);

    ash_asc_parser::number_nodes(&mut program);
    assert_ne!(program.id, UNNUMBERED_NODE);
    assert_eq!(program, twin, "numbering never changes tree equality");
    let PackageItem::Stmt(class_stmt) = &program.packages[0].items[1] else {
        panic!("expected class item");
    };
    let StmtKind::Class(class) = &class_stmt.kind else {
        panic!("expected class");
    };
    assert_ne!(class.id, UNNUMBERED_NODE);
    let StmtKind::Function(getter) = &class.members[0].kind else {
        panic!("expected getter");
    };
    assert!(getter.is_getter && !getter.is_setter);
}
