//! Parser qualified-name / type / span tests (was `parser.rs` unit tests, part 3).

use ash_asc_parser::ast::{
    BinOp, Expr, ExprKind, InterfaceMember, Selector, SelectorKind, Stmt, StmtKind, UnOp,
};
use ash_ast::xml::XmlNode;
// Handwritten-parser oracle: this case pins a reference E4X diagnostic
// cascade not yet ported to the Chumsky default.
use ash_asc_parser::parser::parse;
/// `n`th function-body binding's initializer.
fn var_init(body: &[Stmt], n: usize) -> &Expr {
    let StmtKind::Var(decl) = &body[n].kind else {
        panic!("expected var at {n}");
    };
    decl.bindings[0].init.as_ref().expect("init")
}

fn assert_qualified_forms(body: &[Stmt]) {
    let init = |n: usize| var_init(body, n);
    // Bare `ns::name` → Qualified (primary attribute-expression start).
    assert!(matches!(
        &init(0).kind,
        ExprKind::Qualified(q) if !q.is_attr && q.name.as_deref() == Some("name") && q.qualifier.is_some()
    ));
    // `o.ns::attr` → Member(Qualified).
    assert!(matches!(
        &init(1).kind,
        ExprKind::Member { selector: Selector { kind: SelectorKind::Qualified(q), .. }, .. }
        if !q.is_attr && q.name.as_deref() == Some("attr")
    ));
    // `(e)::m` → Qualified over a paren qualifier.
    assert!(matches!(
        &init(2).kind,
        ExprKind::Qualified(q) if matches!(q.qualifier.as_deref(), Some(Expr { kind: ExprKind::Paren(_), .. }))
    ));
}

fn assert_qualified_attr_forms(body: &[Stmt]) {
    let init = |n: usize| var_init(body, n);
    // `o.@[key]` → Member(Qualified computed).
    assert!(matches!(
        &init(3).kind,
        ExprKind::Member { selector: Selector { kind: SelectorKind::Qualified(q), .. }, .. }
        if q.computed.is_some()
    ));
    // `@id` → Qualified attr.
    assert!(matches!(
        &init(4).kind,
        ExprKind::Qualified(q) if q.is_attr && q.name.as_deref() == Some("id")
    ));
}

#[test]
fn qualified_and_attr_forms_parse() {
    let p = parse(
        r"
            function f(o:Object):void {
                var a = ns::name;
                var b = o.ns::attr;
                var c = (e)::m;
                var d = o.@[key];
                var g = @id;
            }
        ",
    )
    .expect("qualified forms parse");
    let StmtKind::Function(f) = &p.statements[0].kind else {
        panic!("expected function");
    };
    let body = f.body.as_ref().unwrap();
    assert_qualified_forms(body);
    assert_qualified_attr_forms(body);
}

#[test]
fn type_expressions_parse() {
    let p = parse(
        r"
            var v:Vector.<Vector.<int>> = new <Vector.<int>>[];
            function f(x:String?, y:*):void {
                var ok:Boolean = x is String;
                var s:String = y as String;
                var t:Boolean = y instanceof Foo;
            }
        ",
    )
    .expect("type expressions parse");
    let StmtKind::Var(v) = &p.statements[0].kind else {
        panic!("expected var");
    };
    let ty = v.bindings[0].ty.as_ref().expect("type");
    assert_eq!(ty.qualified(), "Vector.<Vector.<int>>");
    // Nested `>>` split into two closes (no leftover tokens).
    let init = v.bindings[0].init.as_ref().expect("init");
    assert!(matches!(
        &init.kind,
        ExprKind::Vector { ty, .. } if ty.qualified() == "Vector.<int>"
    ));
    let StmtKind::Function(f) = &p.statements[1].kind else {
        panic!("expected function");
    };
    assert!(f.sig.params[0].ty.as_ref().is_some_and(|t| t.nullable));
    assert!(
        f.sig.params[1]
            .ty
            .as_ref()
            .is_some_and(ash_asc_parser::ast::TypeRef::is_star)
    );
    let body = f.body.as_ref().unwrap();
    let StmtKind::Var(ok) = &body[0].kind else {
        panic!("expected var");
    };
    assert!(matches!(
        &ok.bindings[0].init.as_ref().expect("init").kind,
        ExprKind::Is { ty, .. } if ty.qualified() == "String"
    ));
    // `y as String` keeps the ternary `?` for later: no nullable theft.
    let p2 = parse("var q = y as String ? 1 : 2;").expect("as-then-ternary parses");
    let StmtKind::Var(q) = &p2.statements[0].kind else {
        panic!("expected var");
    };
    assert!(matches!(
        &q.bindings[0].init.as_ref().expect("init").kind,
        ExprKind::Conditional { .. }
    ));
}

#[test]
fn typeof_and_bare_void_parse() {
    let p = parse(r"var s:String = typeof undefined;").expect("typeof parses");
    let StmtKind::Var(v) = &p.statements[0].kind else {
        panic!("expected var");
    };
    assert!(matches!(
        &v.bindings[0].init.as_ref().expect("init").kind,
        ExprKind::Unary {
            op: UnOp::Typeof,
            ..
        }
    ));
}

#[test]
fn for_in_binding_ignores_in() {
    // `for (x in …)` and `for each (… in …)`: `in` ends the target.
    let p = parse(
        r"
            function f(o:Object):void {
                for (x in o) { trace(x); }
                for each (v in o) { trace(v); }
                for each (a[i] in o) { trace(a[i]); }
            }
        ",
    )
    .expect("for-in forms parse");
    let StmtKind::Function(f) = &p.statements[0].kind else {
        panic!("expected function");
    };
    let body = f.body.as_ref().unwrap();
    assert!(matches!(&body[0].kind, StmtKind::ForIn { each: false, .. }));
    assert!(matches!(&body[1].kind, StmtKind::ForIn { each: true, .. }));
    let StmtKind::ForIn { target, .. } = &body[2].kind else {
        panic!("expected for-in");
    };
    assert!(matches!(&target.kind, ExprKind::Ident(n) if n == "o"));
}

#[test]
fn interface_init_block_parses() {
    let p = parse(
        r#"
            interface ITest2 {
                {
                    trace("init must not run");
                }
                function method();
                function method2();
            }
        "#,
    )
    .expect("interface with init block parses");
    let StmtKind::Interface(i) = &p.statements[0].kind else {
        panic!("expected interface");
    };
    assert_eq!(i.name, "ITest2");
    assert_eq!(i.members.len(), 3);
    assert!(matches!(i.members[0], InterfaceMember::Init(_)));
    assert!(matches!(
        &i.members[1],
        InterfaceMember::Method { name: Some(n), .. } if n == "method"
    ));
}

#[test]
fn interface_accessors_live_on_the_method_not_attrs() {
    // `function get/set` on an interface method sets the method's
    // accessor flags; the attribute words never carry `get`/`set`.
    let p = parse(
        "interface I { function get size():int; function set size(v:int):void; function run():void; }",
    )
    .expect("interface accessors parse");
    let StmtKind::Interface(i) = &p.statements[0].kind else {
        panic!("expected interface");
    };
    let flags: Vec<(bool, bool)> = i
        .members
        .iter()
        .map(|m| match m {
            InterfaceMember::Method {
                attrs,
                is_getter,
                is_setter,
                ..
            } => {
                assert!(
                    !attrs.has_word("get") && !attrs.has_word("set"),
                    "attrs: {attrs}"
                );
                (*is_getter, *is_setter)
            }
            InterfaceMember::Init(_) => panic!("expected method member"),
        })
        .collect();
    assert_eq!(flags, [(true, false), (false, true), (false, false)]);
}

#[test]
fn namespace_qualified_definitions_parse() {
    let p = parse(
        r#"
            namespace ruffle = "https://example.com/ns";
            ruffle function method():void {
                trace("ns method");
            }
        "#,
    )
    .expect("namespace-qualified definition parses");
    assert!(matches!(
        &p.statements[1].kind,
        StmtKind::Function(f) if f.name.as_deref() == Some("method") && f.attrs.has_word("ruffle")
    ));
}

#[test]
fn e4x_entities_decode() {
    let p = parse(r"var x:XML = <a>R &amp; D &lt;t&gt; &#65;&#x42;</a>;").expect("entities parse");
    let StmtKind::Var(v) = &p.statements[0].kind else {
        panic!("expected var");
    };
    let Some(e) = &v.bindings[0].init else {
        panic!("expected init");
    };
    let ExprKind::Xml { root, .. } = &e.kind else {
        panic!("expected XML");
    };
    let mut text = String::new();
    collect_text(&root.root, &mut text);
    assert!(text.contains("R & D <t> AB"), "decoded: {text}");
}

#[test]
fn e4x_cdata_comment_and_pi_stay_raw() {
    // CDATA/comment/PI markup is verbatim (`Raw`): entities inside
    // CDATA must not decode, while ordinary text still decodes.
    let p = parse(
        r"var x:XML = <a>plain &amp; text<![CDATA[<raw> &amp;]]>user<!-- c --><?pi data?></a>;",
    )
    .expect("raw markup parses");
    let StmtKind::Var(v) = &p.statements[0].kind else {
        panic!("expected var");
    };
    let Some(e) = &v.bindings[0].init else {
        panic!("expected init");
    };
    let ExprKind::Xml { root, .. } = &e.kind else {
        panic!("expected XML");
    };
    let mut texts = String::new();
    collect_text(&root.root, &mut texts);
    assert!(
        has_node(
            &root.root,
            &|n| matches!(n, XmlNode::CData { text, .. } if text == "<raw> &amp;")
        ),
        "CDATA verbatim: {root:?}"
    );
    assert!(
        has_node(
            &root.root,
            &|n| matches!(n, XmlNode::Comment { text, .. } if text == " c ")
        ),
        "comment verbatim: {root:?}"
    );
    assert!(
        texts.contains("plain & text"),
        "ordinary text decoded: {texts}"
    );
}

fn collect_text(node: &XmlNode<Box<Expr>>, out: &mut String) {
    match node {
        XmlNode::Text { decoded, .. } => out.push_str(decoded),
        XmlNode::Element(element) => {
            for child in &element.children {
                collect_text(child, out);
            }
        }
        XmlNode::Fragment(fragment) => {
            for child in &fragment.children {
                collect_text(child, out);
            }
        }
        _ => {}
    }
}

fn has_node(node: &XmlNode<Box<Expr>>, pred: &dyn Fn(&XmlNode<Box<Expr>>) -> bool) -> bool {
    if pred(node) {
        return true;
    }
    match node {
        XmlNode::Element(element) => element.children.iter().any(|c| has_node(c, pred)),
        XmlNode::Fragment(fragment) => fragment.children.iter().any(|c| has_node(c, pred)),
        _ => false,
    }
}

#[test]
fn e4x_unterminated_literal_error() {
    // The reference `parseXMLElement` only matches token shapes and never
    // compares the close name with the open name (`Parser.java:1214-1268`).
    // `<a></b>` therefore parses cleanly; the NoMatchingTag diagnostic is
    // emitted only when content scanning reaches EOS before its `</`
    // (`Parser.java:1240-1244`).
    let err = parse(r"var x:XML = <a>;").unwrap_err();
    assert!(
        err.message
            .contains("Syntax error: XML does not have matching begin and end tags."),
        "got: {err}"
    );
}

#[test]
fn e4x_mismatched_close_name_is_accepted() {
    // Mirrors `parseXMLElement`'s token-shape-only close: whatever XMLNAME
    // follows `</` is consumed (`Parser.java:1245-1259`).
    parse(r"var x:XML = <a></b>;").expect("mismatched close name is not an error");
}

#[test]
fn every_expr_carries_span() {
    // `var x = 1 + 2 * 3;`: offsets — `1`@8, `2`@12, `3`@16 (line 1).
    let p = parse("var x = 1 + 2 * 3;").expect("parses");
    let StmtKind::Var(v) = &p.statements[0].kind else {
        panic!("expected var");
    };
    let init = v.bindings[0].init.as_ref().expect("init");
    assert_eq!(init.span.offset, 8);
    assert_eq!(init.span.line, 1);
    let ExprKind::Binary {
        left,
        right,
        op: BinOp::Add,
    } = &init.kind
    else {
        panic!("expected add");
    };
    assert_eq!(left.span.offset, 8);
    let ExprKind::Number(n) = &left.kind else {
        panic!("expected number");
    };
    assert_eq!(n, "1");
    let ExprKind::Binary {
        left: rl,
        right: rr,
        op: BinOp::Mul,
    } = &right.kind
    else {
        panic!("expected mul");
    };
    assert_eq!(rl.span.offset, 12);
    assert_eq!(rr.span.offset, 16);
    // Multiline: the operator on line 2 keeps line 2.
    let p2 = parse("var x = 1\n  + 2;").expect("parses");
    let StmtKind::Var(v2) = &p2.statements[0].kind else {
        panic!("expected var");
    };
    let init2 = v2.bindings[0].init.as_ref().expect("init");
    assert_eq!(init2.span.line, 1);
    assert_eq!(init2.span.offset, 8);
    let ExprKind::Binary { right: r2, .. } = &init2.kind else {
        panic!("expected binary");
    };
    assert_eq!(r2.span.line, 2);
}
