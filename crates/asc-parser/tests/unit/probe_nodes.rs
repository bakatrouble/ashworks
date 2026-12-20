//! Java-derived parser-node semantics (node-probe + features probes).
//!
//! Java references (`modules/asc/src/java/macromedia/asc/parser/`):
//! - `ParenExpressionNode` vs `ParenListExpressionNode`: `(e)` is a
//!   single parenthesized expression, `(a, b)` a list expression.
//! - `MemberExpressionNode` + `GetExpressionNode`: `.name`, `[e]`,
//!   `ns::name`, `..name`, `.(e)` filter, `.<T>` apply-type selectors.
//! - `TypeExpressionNode`: dotted/apply type names nest structuraly
//!   (`Vector.<Vector.<int>>`); a trailing `?` is the nullable
//!   annotation, only in annotation positions.
//! - `ParameterListNode` / `ParameterNode` / `RestParameterNode`
//!   (`toCanonicalString` ref/typeref/default branches): defaults keep
//!   their literal form (number, string-with-`<`, null, boolean,
//!   identifier), a missing default stays absent, `...rest` marks
//!   the rest parameter. `FunctionSignatureNode` also backs the
//!   interface-method form.
//! - `PackageNameNode`: dotted package names (and the URL-string
//!   form evaluated by the probe).
//! - `UsePrecisionNode` / `UseRoundingNode` / `UseNumericNode` /
//!   `UsePragmaNode`: `use precision N`, `use rounding MODE`,
//!   `use numeric N`, `use id arg` pragma items; every rounding mode
//!   string (`HALF_EVEN`, `DOWN`, `FLOOR`, `UP`, `CEILING`,
//!   `HALF_DOWN`, …) parses.
//! - `embedding/avmplus/Features` clinit: with no system properties
//!   (`!ES4 && !AS3`) the defaults turn AS3+E4X on, which sets
//!   `HAS_NONIDENTFIELDNAMES`, `HAS_REGULAREXPRESSIONS`,
//!   `HAS_LABELEDSTATEMENTS` and XML literals — the Rust parser
//!   accepts that syntax unconditionally (the feature-gated-off
//!   shapes have no switch here).
//!
//! The Rust AST mirrors these nodes (`ExprKind::Paren`,
//! `SelectorKind::*`, `TypeExpression`, `Param`, `PragmaItem`,
//! `StmtKind::Labeled`). Java evaluation delegation (`evaluate()` via a
//! proxy `Evaluator`, `BoxNode.isLiteralInteger`, `CommentNode`,
//! `toCanonicalString`, member `origToken`) has no parser-level
//! counterpart and is recorded as a gap, not asserted.

use ash_asc_parser::ast::StmtKind;
use ash_asc_parser::ast::{ExprKind, ObjectKey, PackageItem, Param, PragmaArg, SelectorKind, Stmt};
use ash_asc_parser::parser::parse;

fn only_stmt(src: &str) -> Stmt {
    let program = parse(src).expect("fixture parses");
    program
        .statements
        .into_iter()
        .next()
        .expect("one top-level statement")
}

fn expr_of(src: &str) -> ash_asc_parser::ast::Expr {
    match only_stmt(src).kind {
        StmtKind::Expr(e) => e,
        other => panic!("expected expression statement, got {other:?}"),
    }
}

fn member_selector(src: &str) -> SelectorKind {
    match expr_of(src).kind {
        ExprKind::Member { selector, .. } => selector.kind,
        other => panic!("expected member expression in {src:?}, got {other:?}"),
    }
}

#[test]
fn paren_single_and_list_shapes() {
    // ParenExpressionNode (single) vs ParenListExpressionNode (list).
    let single = expr_of("(x);");
    assert!(matches!(single.kind, ExprKind::Paren(ref items) if items.len() == 1));
    let list = expr_of("(a, b);");
    assert!(matches!(list.kind, ExprKind::Paren(ref items) if items.len() == 2));
    // A parenthesized number keeps its raw literal text and is not a
    // pass-inserted Box (BoxNode has no surface syntax in the port).
    let num = expr_of("(42);");
    match num.kind {
        ExprKind::Paren(items) => {
            assert!(matches!(items[0].kind, ExprKind::Number(ref raw) if raw == "42"));
        }
        other => panic!("expected Paren(Number), got {other:?}"),
    }
}

#[test]
fn member_selector_forms() {
    // GetExpressionNode `.name`.
    assert_eq!(
        member_selector("a.b;"),
        SelectorKind::Name(ash_asc_parser::Symbol::intern("b"))
    );
    // Brackets `[e]`.
    match member_selector("a[c];") {
        SelectorKind::Computed(e) => {
            assert!(matches!(e.kind, ExprKind::Ident(ref n) if n == "c"));
        }
        other => panic!("expected Computed, got {other:?}"),
    }
}

#[test]
fn member_qualified_and_attribute_forms() {
    // Qualified `ns::name` in value position is a Qualified
    // expression (QualifiedIdentifierNode), not a member selector.
    match expr_of("a::b;").kind {
        ExprKind::Qualified(q) => {
            assert_eq!(q.name.as_deref(), Some("b"));
            assert!(!q.is_attr);
            assert!(matches!(
                q.qualifier.expect("qualifier").kind,
                ExprKind::Ident(ref n) if n == "a"
            ));
        }
        other => panic!("expected Qualified, got {other:?}"),
    }
    // Attribute `@name`.
    match member_selector("a.@b;") {
        SelectorKind::Qualified(q) => {
            assert_eq!(q.name.as_deref(), Some("b"));
            assert!(q.is_attr);
        }
        other => panic!("expected attribute Qualified, got {other:?}"),
    }
    // Descendants `..name` (DOUBLEDOT_TOKEN).
    match member_selector("a..b;") {
        SelectorKind::Descendants(inner) => {
            assert_eq!(
                *inner,
                SelectorKind::Name(ash_asc_parser::Symbol::intern("b"))
            );
        }
        other => panic!("expected Descendants, got {other:?}"),
    }
    // Filter `.(e)`.
    match member_selector("a.(b);") {
        SelectorKind::Filter(items) => assert_eq!(items.len(), 1),
        other => panic!("expected Filter, got {other:?}"),
    }
}

#[test]
fn member_apply_type_selector() {
    // Apply-type `.<T>` on a Vector construction.
    match expr_of("new Vector.<int>();;").kind {
        ExprKind::New { callee, .. } => match callee.kind {
            ExprKind::Member { selector, .. } => match selector.kind {
                SelectorKind::ApplyType(args) => {
                    assert_eq!(args.len(), 1);
                    assert_eq!(args[0].qualified(), "int");
                }
                other => panic!("expected ApplyType, got {other:?}"),
            },
            other => panic!("expected Member callee, got {other:?}"),
        },
        ExprKind::Member { .. } => panic!("new must stay a New expression"),
        other => panic!("unexpected: {other:?}"),
    }
}

#[test]
fn type_expressions_nest_and_carry_nullability() {
    // TypeExpressionNode: `Vector.<Vector.<int>>` nests structurally
    // and prints in dotted/apply form.
    let stmt = only_stmt("var v:Vector.<Vector.<int>>;");
    let StmtKind::Var(def) = stmt.kind else {
        panic!("expected var declaration");
    };
    let ty = def.bindings[0].ty.as_ref().expect("typed binding");
    assert_eq!(ty.qualified(), "Vector.<Vector.<int>>");
    assert!(!ty.nullable);
    // Nullable annotation (`String?`) is annotation-position only.
    let stmt = only_stmt("var s:String?;");
    let StmtKind::Var(def) = stmt.kind else {
        panic!("expected var declaration");
    };
    let ty = def.bindings[0].ty.as_ref().expect("typed binding");
    assert!(ty.nullable);
    assert!(ty.is_name("String"), "{ty:?}");
    // `*` is the any type.
    let stmt = only_stmt("var a:*;");
    let StmtKind::Var(def) = stmt.kind else {
        panic!("expected var declaration");
    };
    let ty = def.bindings[0].ty.as_ref().expect("typed binding");
    assert!(ty.is_star());
}

fn params_of(src: &str) -> Vec<Param> {
    match only_stmt(src).kind {
        StmtKind::Function(f) => f.sig.params,
        other => panic!("expected function, got {other:?}"),
    }
}

fn assert_literal_param_defaults(params: &[Param]) {
    let by_name = |n: &str| params.iter().find(|p| p.name == n).expect(n);
    assert_eq!(by_name("a").ty.as_ref().expect("ty a").qualified(), "int");
    assert!(matches!(
        by_name("a").default.as_ref().expect("default a").kind,
        ExprKind::Number(ref raw) if raw == "3"
    ));
    assert!(matches!(
        by_name("b").default.as_ref().expect("default b").kind,
        ExprKind::Str(ref s) if s == "x<y"
    ));
}

fn assert_null_bool_ident_and_rest_defaults(params: &[Param]) {
    let by_name = |n: &str| params.iter().find(|p| p.name == n).expect(n);
    assert!(matches!(
        by_name("c").default.as_ref().expect("default c").kind,
        ExprKind::Null
    ));
    assert!(matches!(
        by_name("d").default.as_ref().expect("default d").kind,
        ExprKind::Bool(true)
    ));
    assert!(matches!(
        by_name("e").default.as_ref().expect("default e").kind,
        ExprKind::Ident(ref n) if n == "other"
    ));
    assert!(by_name("g").default.is_none());
    assert!(by_name("rest").rest);
    assert!(!by_name("c").rest);
}

#[test]
fn parameter_defaults_keep_literal_forms_and_rest() {
    // ParameterNode.toCanonicalString default branches: number,
    // string (with `<`), null, boolean, identifier, absent; plus a
    // typed parameter and a RestParameterNode.
    let params = params_of(
        "function f(a:int = 3, b:String = \"x<y\", c = null, d:Boolean = true, e = other, g, ...rest):void {}",
    );
    assert_literal_param_defaults(&params);
    assert_null_bool_ident_and_rest_defaults(&params);
}

#[test]
fn interface_method_uses_function_signature_shape() {
    // FunctionSignatureNode in interface position.
    let stmt = only_stmt("interface I { function m(a:int = 3):String; }");
    let StmtKind::Interface(def) = stmt.kind else {
        panic!("expected interface");
    };
    assert_eq!(def.name, "I");
    assert_eq!(def.members.len(), 1);
    match &def.members[0] {
        ash_asc_parser::ast::InterfaceMember::Method { name, sig, .. } => {
            assert_eq!(name.as_deref(), Some("m"));
            assert_eq!(sig.params.len(), 1);
            assert_eq!(
                sig.return_type.as_ref().expect("return type").qualified(),
                "String"
            );
        }
        other @ ash_asc_parser::ast::InterfaceMember::Init(_) => {
            panic!("expected interface method, got {other:?}")
        }
    }
}

#[test]
fn package_names_dotted_and_anonymous() {
    // PackageNameNode: dotted name joins with `.`; bare `package`
    // carries no name.
    let program = parse("package com.acme.deep { }").expect("dotted package parses");
    assert_eq!(program.packages.len(), 1);
    assert_eq!(program.packages[0].name.as_deref(), Some("com.acme.deep"));
    let program = parse("package { }").expect("anonymous package parses");
    assert_eq!(program.packages[0].name, None);
    assert!(program.packages[0].items.is_empty());
    // Package items keep their order (Import before Stmt).
    let program = parse("package p { import a.b.C; var x:int; }").expect("package items parse");
    let items = &program.packages[0].items;
    assert!(matches!(items[0], PackageItem::Import(_)));
    assert!(matches!(items[1], PackageItem::Stmt(_)));
}

#[test]
fn use_pragma_items_parse_all_forms() {
    // UsePrecisionNode / UseRoundingNode / UseNumericNode /
    // UsePragmaNode items: name + optional argument.
    let items_of = |src: &str| match only_stmt(src).kind {
        StmtKind::UsePragma(items) => items,
        other => panic!("expected UsePragma for {src:?}, got {other:?}"),
    };
    let precision = items_of("use precision 12;");
    assert_eq!(precision.len(), 1);
    assert_eq!(precision[0].name, "precision");
    assert!(matches!(
        precision[0].arg,
        Some(PragmaArg::Number(ref n)) if n == "12"
    ));
    // Every UseRoundingNode constructor mode string keeps its text.
    for mode in [
        "HALF_EVEN",
        "DOWN",
        "FLOOR",
        "UP",
        "CEILING",
        "HALF_DOWN",
        "OTHER",
    ] {
        let items = items_of(&format!("use rounding {mode};"));
        assert_eq!(items[0].name, "rounding", "mode {mode}");
        assert!(
            matches!(&items[0].arg, Some(PragmaArg::Ident(s)) if s == mode),
            "mode {mode} arg: {:?}",
            items[0].arg
        );
    }
    let numeric = items_of("use numeric 3;");
    assert_eq!(numeric[0].name, "numeric");
    let multi = items_of("use precision 34, rounding UP;");
    assert_eq!(multi.len(), 2);
    assert_eq!(multi[1].name, "rounding");
}

#[test]
fn feature_syntax_from_default_clinit_branch() {
    // Features <clinit> defaults-all-on branch (plain probe): regexp
    // literals with validated flags, labeled statements, E4X XML
    // literals, non-identifier object keys, qualified identifiers.
    match expr_of("/ab+c*/gi;").kind {
        ExprKind::Regex { pattern, flags } => {
            assert_eq!(pattern, "ab+c*");
            assert_eq!(flags, "gi");
        }
        other => panic!("expected Regex, got {other:?}"),
    }
    // An unsupported regexp flag is a lex/parse error (flag validation).
    assert!(parse("var r = /x/z;").is_err(), "bad regexp flag must fail");
    // LabeledStatementNode.
    let stmt = only_stmt("function f():void { done: return; }");
    let StmtKind::Function(f) = stmt.kind else {
        panic!("expected function");
    };
    let body = f.body.expect("body");
    assert!(matches!(
        &body[0].kind,
        StmtKind::Labeled { label, .. } if label == "done"
    ));
}

#[test]
fn feature_xml_literal() {
    // XML literal (HAS_XMLLITERALS under AS3+E4X defaults).
    match expr_of("<r>hi</r>;;").kind {
        ExprKind::Xml { is_list, .. } => assert!(!is_list),
        other => panic!("expected Xml, got {other:?}"),
    }
}

#[test]
fn feature_object_keys_keep_source_form() {
    // Non-identifier field names keep their source form
    // (HAS_NONIDENTFIELDNAMES): string and numeric keys vs bare ident.
    let obj_stmt = only_stmt("var o:Object = {\"a b\": 1, 42: \"x\", bare: true};");
    let StmtKind::Var(def) = obj_stmt.kind else {
        panic!("expected var declaration");
    };
    match &def.bindings[0].init.as_ref().expect("initializer").kind {
        ExprKind::Object(fields) => {
            assert_eq!(fields.len(), 3);
            assert!(matches!(fields[0].0, ObjectKey::Str(ref s) if s == "a b"));
            assert!(matches!(fields[1].0, ObjectKey::Num(ref n) if n == "42"));
            assert!(matches!(fields[2].0, ObjectKey::Ident(ref n) if n == "bare"));
        }
        other => panic!("expected Object, got {other:?}"),
    }
}

#[test]
fn feature_qualified_ident_value_position() {
    // Qualified identifier in value position (`ns::name`).
    match expr_of("ns::name;").kind {
        ExprKind::Qualified(q) => {
            assert_eq!(q.name.as_deref(), Some("name"));
            assert!(!q.is_attr);
        }
        other => panic!("expected Qualified, got {other:?}"),
    }
}
