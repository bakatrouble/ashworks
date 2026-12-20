//! Parser member-form / type / span tests (was `parser.rs` unit tests, part 2).

use ash_asc_parser::ast::{Expr, ExprKind, Qualified, Selector, SelectorKind, Stmt, StmtKind};
use ash_asc_parser::parser::parse;

// ---------- new member-form / type / span tests ----------

/// `..`, `.@`, `.@ns::`, `.(filter)`, `.<T>` member forms plus
/// `Vector.<T>(…)` call and `new Vector.<T>` without parens.
/// `xml.@name`-shaped member must carry an attribute-qualified selector.
fn assert_attr_member(init: &Expr, expected: &str) {
    assert!(matches!(
        &init.kind,
        ExprKind::Member { selector: Selector { kind: SelectorKind::Qualified(q), .. }, .. }
        if q.is_attr && q.name.as_deref() == Some(expected)
    ));
}

/// `new Vector.<int>(…)` must be a `New` over an apply-type member.
fn assert_apply_new(init: &Expr) {
    let ExprKind::New { callee, args } = &init.kind else {
        panic!("expected new expression");
    };
    assert_eq!(args.len(), 1);
    assert!(matches!(
        &callee.kind,
        ExprKind::Member { selector: Selector { kind: SelectorKind::ApplyType(tys), .. }, .. }
        if tys.len() == 1 && tys[0].qualified() == "int"
    ));
}

/// `xml..x` inner selector must be a bare name; returns it.
fn descendant_name(init: &Expr) -> &str {
    let ExprKind::Member { selector, .. } = &init.kind else {
        panic!("expected descendant member");
    };
    let SelectorKind::Descendants(inner) = &selector.kind else {
        panic!("expected descendants axis");
    };
    let SelectorKind::Name(found) = inner.as_ref() else {
        panic!("expected bare name");
    };
    found
}

/// `xml..@x` inner selector must be an attribute-qualified name; returns it.
fn descendant_qualified(init: &Expr) -> &Qualified {
    let ExprKind::Member { selector, .. } = &init.kind else {
        panic!("expected descendant member");
    };
    let SelectorKind::Descendants(inner) = &selector.kind else {
        panic!("expected descendants axis");
    };
    let SelectorKind::Qualified(found) = inner.as_ref() else {
        panic!("expected qualified name");
    };
    found
}

/// `n`th function-body binding's initializer.
fn var_init(body: &[Stmt], n: usize) -> &Expr {
    let StmtKind::Var(decl) = &body[n].kind else {
        panic!("expected var at {n}");
    };
    decl.bindings[0].init.as_ref().expect("init")
}

#[test]
fn member_forms_parse() {
    let p = parse(
        r"
            function f(xml:XML, ns:Namespace):void {
                var a = xml..item;
                var b = xml..@id;
                var c = xml.@name;
                var d = xml.@ns::attr;
                var e = xml.@*;
                var g = xml.(price > 10);
                var h = new Vector.<int>([1, 2]);
                var i = new Vector.<uint>;
                var j = new Vector.<uint>(100);
                var k = obj.namespace(ns);
            }
        ",
    )
    .expect("member forms parse");
    let StmtKind::Function(f) = &p.statements[0].kind else {
        panic!("expected function");
    };
    let body = f.body.as_ref().unwrap();
    assert_eq!(body.len(), 10);

    let init = |n: usize| var_init(body, n);
    // `xml..item` → Descendants(Name).
    assert_eq!(descendant_name(init(0)), "item");
    // `xml..@id` → Descendants(Qualified(attr)).
    let qualified = descendant_qualified(init(1));
    assert!(qualified.is_attr && qualified.name.as_deref() == Some("id"));
    // `xml.@name` → Qualified(attr).
    assert_attr_member(init(2), "name");
    // `xml.@ns::attr` → Qualified(attr, qualifier).
    assert!(matches!(
        &init(3).kind,
        ExprKind::Member { selector: Selector { kind: SelectorKind::Qualified(q), .. }, .. }
        if q.is_attr && q.name.as_deref() == Some("attr") && q.qualifier.is_some()
    ));
    // `xml.@*` → Qualified(attr, `*`).
    assert_attr_member(init(4), "*");
    // `xml.(price > 10)` → Filter.
    assert!(matches!(
        &init(5).kind,
        ExprKind::Member { selector: Selector { kind: SelectorKind::Filter(conds), .. }, .. }
        if conds.len() == 1
    ));
    assert_eq!(body.len(), 10);
}

#[test]
fn member_apply_call_forms_parse() {
    // Same unit, second half: `new Vector`/call member forms.
    let p = parse(
        r"
            function f(xml:XML, ns:Namespace):void {
                var a = xml..item;
                var b = xml..@id;
                var c = xml.@name;
                var d = xml.@ns::attr;
                var e = xml.@*;
                var g = xml.(price > 10);
                var h = new Vector.<int>([1, 2]);
                var i = new Vector.<uint>;
                var j = new Vector.<uint>(100);
                var k = obj.namespace(ns);
            }
        ",
    )
    .expect("member forms parse");
    let StmtKind::Function(f) = &p.statements[0].kind else {
        panic!("expected function");
    };
    let body = f.body.as_ref().unwrap();
    let init = |n: usize| var_init(body, n);
    // `new Vector.<int>([1, 2])` → New(Member(Vector, ApplyType)).
    assert_apply_new(init(6));
    // `new Vector.<uint>` (no parens) and `(100)`.
    assert!(matches!(&init(7).kind, ExprKind::New { args, .. } if args.is_empty()));
    assert!(matches!(&init(8).kind, ExprKind::New { args, .. } if args.len() == 1));
    // `obj.namespace(ns)` — keyword member name + call.
    assert!(matches!(
        &init(9).kind,
        ExprKind::Call { callee, args } if args.len() == 1 && matches!(&callee.kind,
            ExprKind::Member { selector: Selector { kind: SelectorKind::Name(n), .. }, .. } if n == "namespace")
    ));
}
