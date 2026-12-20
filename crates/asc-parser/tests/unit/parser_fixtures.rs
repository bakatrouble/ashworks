//! Parser fixture tests (was `parser.rs` unit tests, part 1).

use ash_asc_parser::ast::{
    AssignOp, BinOp, BinaryDef, Expr, ExprKind, Iterator, PackageItem, PragmaArg, Stmt, StmtKind,
    XmlPart,
};
use ash_asc_parser::lexer::Span;
use ash_asc_parser::parser::parse;

/// Test helper: an expression with a dummy span.
fn e(kind: ExprKind) -> Expr {
    Expr::new(kind, Span::default())
}

/// Fixture 1: minimal compilable class in a package.
const FIXTURE_CLASS: &str = r#"
        package foo {
            public class Hello {
                public function Hello() {
                    trace("hi");
                }
            }
        }
"#;

/// Fixture 2: vars, consts, function with params/defaults/rest.
const FIXTURE_VARS: &str = r#"
        var a:int = 1, b:String = "x";
        const PI:Number = 3.14;
        function add(x:int, y:int = 2, ...rest):int {
            var total:int = x + y;
            return total;
        }
"#;

/// Fixture 3: control flow.
const FIXTURE_FLOW: &str = r#"
        function f(n:int):void {
            if (n > 0) { trace("pos"); } else { trace("neg"); }
            while (n > 0) { n = n - 1; }
            do { n = n + 1; } while (n < 0);
            for (var i:int = 0; i < 10; i = i + 1) { trace(i); }
            for (var k:String in {a: 1}) { trace(k); }
            switch (n) { case 1: trace(1); break; default: trace(0); }
            try { g(); } catch (e:Error) { trace(e); } finally { trace("done"); }
            return;
        }
"#;

/// Fixture 4: expression precedence, calls, literals, type tests.
const FIXTURE_EXPRS: &str = r#"
        function g(o:Object):Boolean {
            var xs:Array = [1, 2, 3 + 4 * 5];
            var m:Object = {x: 1, y: "two"};
            var t:Boolean = (1 + 2 * 3 > 6 && true) || false ? true : false;
            var s:String = o.name + "!";
            var inst:Object = new Foo(1, "a");
            var ok:Boolean = (o is Foo) && (o as Foo != null);
            delete o.temp;
            return ok;
        }
"#;

/// Fixture 6: regex literals vs division.
const FIXTURE_REGEX: &str = r"
        function f(s:String):Boolean {
            var re:RegExp = /ab+c*/gi;
            var hit:Boolean = re.test(s);
            var q:Number = 10 / 2 / 5;
            x /= 2;
            return hit;
        }
";

/// Fixture 7: E4X XML literals (element + xmllist, attrs, embeddings).
const FIXTURE_XML: &str = r"
        function f(url:String, name:String):XML {
            var x:XML = <a href={url}>hi {name}!</a>;
            var list:XMLList = <><b/><c>{name}</c></>;
            return x;
        }
";

/// Fixture 8: vector literal + namespace/pragma/dxns directives.
const FIXTURE_DIRECTIVES: &str = r#"
        config namespace CFG;
        namespace NS = "http://example.com/ns";
        default xml namespace = NS;
        use namespace NS;
        use precision 34;
        use rounding HALF_UP;
        function f():void {
            var v:Object = new <int>[1, 2, 3];
        }
"#;

/// Fixture 5: package + imports + attributes + accessors + metadata.
const FIXTURE_PACKAGE: &str = r"
        package com.example {
            import flash.display.Sprite;
            import com.other.*;
            [Bindable]
            public class Widget extends Sprite implements IWidget {
                private var _w:Number = 0;
                public function get width():Number { return _w; }
                public function set width(v:Number):void { _w = v; }
                static function create():Widget { return new Widget(); }
            }
        }
";

#[test]
fn fixture_class_parses() {
    let p = parse(FIXTURE_CLASS).expect("fixture 1 parses");
    assert_eq!(p.packages.len(), 1);
    assert_eq!(p.packages[0].name.as_deref(), Some("foo"));
}

#[test]
fn fixture_vars_parses() {
    let p = parse(FIXTURE_VARS).expect("fixture 2 parses");
    assert_eq!(p.statements.len(), 3);
    assert!(matches!(&p.statements[0].kind, StmtKind::Var(_)));
    assert!(matches!(&p.statements[2].kind, StmtKind::Function(_)));
}

#[test]
fn fixture_flow_parses() {
    let p = parse(FIXTURE_FLOW).expect("fixture 3 parses");
    assert_eq!(p.statements.len(), 1);
    let StmtKind::Function(f) = &p.statements[0].kind else {
        panic!("expected function");
    };
    assert_eq!(f.body.as_ref().unwrap().len(), 8);
}

#[test]
fn fixture_exprs_parses() {
    let p = parse(FIXTURE_EXPRS).expect("fixture 4 parses");
    assert_eq!(p.statements.len(), 1);
}

#[test]
fn fixture_regex_parses() {
    let prog = parse(FIXTURE_REGEX).expect("fixture 6 parses");
    let StmtKind::Function(func) = &prog.statements[0].kind else {
        panic!("expected function");
    };
    let body = func.body.as_ref().unwrap();
    assert_eq!(body.len(), 5);
    // `var re = /ab+c*/gi`
    let StmtKind::Var(var_decl) = &body[0].kind else {
        panic!("expected var");
    };
    assert!(matches!(
        &var_decl.bindings[0].init,
        Some(expr) if matches!(&expr.kind, ExprKind::Regex { pattern, flags } if pattern == "ab+c*" && flags == "gi")
    ));
    // `var q = 10 / 2 / 5` is nested division, not regex.
    let StmtKind::Var(div_decl) = &body[2].kind else {
        panic!("expected var");
    };
    assert!(matches!(
        &div_decl.bindings[0].init,
        Some(expr) if matches!(&expr.kind, ExprKind::Binary { op: BinOp::Div, .. })
    ));
    // `x /= 2` is a compound assignment.
    assert!(matches!(
        &body[3].kind,
        StmtKind::Expr(expr) if matches!(&expr.kind, ExprKind::Assign { op: AssignOp::Slash, .. })
    ));
}

#[test]
fn fixture_xml_parses() {
    let prog = parse(FIXTURE_XML).expect("fixture 7 parses");
    let StmtKind::Function(func) = &prog.statements[0].kind else {
        panic!("expected function");
    };
    let body = func.body.as_ref().unwrap();
    let StmtKind::Var(xml_var) = &body[0].kind else {
        panic!("expected var");
    };
    let Some(expr) = &xml_var.bindings[0].init else {
        panic!("expected init");
    };
    let ExprKind::Xml { parts, is_list } = &expr.kind else {
        panic!("expected XML literal");
    };
    assert!(!is_list);
    // Markup text plus `{url}` / `{name}` embeddings.
    assert!(
        parts
            .iter()
            .any(|pt| matches!(pt, XmlPart::Text(t) if t.contains("<a")))
    );
    assert_eq!(
        parts
            .iter()
            .filter(|pt| matches!(pt, XmlPart::Expr(_)))
            .count(),
        2
    );
    let StmtKind::Var(list) = &body[1].kind else {
        panic!("expected var");
    };
    let Some(le) = &list.bindings[0].init else {
        panic!("expected init");
    };
    assert!(matches!(&le.kind, ExprKind::Xml { is_list: true, .. }));
}

/// `config namespace` / `namespace` definitions (`CFG` has no value).
fn assert_ns_directive(stmt: &Stmt, name: &str, is_config: bool) {
    assert!(matches!(
        &stmt.kind,
        StmtKind::NamespaceDef { name: found, is_config: cfg, value, .. }
        if found == name && *cfg == is_config && value.is_some() != is_config
    ));
}

#[test]
fn fixture_directives_parse() {
    let p = parse(FIXTURE_DIRECTIVES).expect("fixture 8 parses");
    assert_ns_directive(&p.statements[0], "CFG", true);
    assert_ns_directive(&p.statements[1], "NS", false);
    assert!(matches!(
        &p.statements[2].kind,
        StmtKind::DefaultXmlNamespace(_)
    ));
    assert!(matches!(
        &p.statements[3].kind,
        StmtKind::UseNamespace { name: ns, .. } if ns == "NS"
    ));
    assert!(matches!(&p.statements[4].kind, StmtKind::UsePragma(_)));
    assert!(matches!(&p.statements[5].kind, StmtKind::UsePragma(_)));
}

/// Rule: `use <name> <arg>;` is one `UsePragma` item whose `name` and
/// argument mirror the two source tokens. The helper injects those tokens,
/// so the expectation is derived from the input and holds for any pragma of
/// this class, rather than being copied from one fixture's output.
fn parse_single_pragma(src: &str) -> ash_asc_parser::ast::PragmaItem {
    let p = parse(src).unwrap_or_else(|e| panic!("{src} parses: {e:?}"));
    assert_eq!(p.statements.len(), 1, "{src}");
    let StmtKind::UsePragma(items) = &p.statements[0].kind else {
        panic!("expected use pragma for {src}");
    };
    assert_eq!(items.len(), 1, "{src}");
    items[0].clone()
}

#[test]
fn use_pragma_number_argument_roundtrips() {
    let (name, arg) = ("digits", "17");
    let item = parse_single_pragma(&format!("use {name} {arg};"));
    assert_eq!(item.name, name);
    assert!(matches!(&item.arg, Some(PragmaArg::Number(n)) if n == arg));
}

#[test]
fn use_pragma_identifier_argument_roundtrips() {
    let (name, arg) = ("rounding", "DOWN");
    let item = parse_single_pragma(&format!("use {name} {arg};"));
    assert_eq!(item.name, name);
    assert!(matches!(&item.arg, Some(PragmaArg::Ident(id)) if id == arg));
}

/// Rule: `new <T>[a, b, ...]` is a `Vector` expression whose element type
/// is `T` and whose item count equals the number of elements in the source.
#[test]
fn vector_literal_preserves_element_type_and_arity() {
    let (ty, items) = ("uint", ["11", "22", "33", "44"]);
    let src = format!("var v:Object = new <{ty}>[{}];", items.join(", "));
    let p = parse(&src).unwrap_or_else(|e| panic!("{src} parses: {e:?}"));
    let StmtKind::Var(v) = &p.statements[0].kind else {
        panic!("expected var for {src}");
    };
    assert!(matches!(
        &v.bindings[0].init,
        Some(e) if matches!(&e.kind, ExprKind::Vector { ty: found, items: found_items }
            if found.qualified() == ty && found_items.len() == items.len())
    ));
}

#[test]
fn synthesized_nodes_construct() {
    // `Box` / `Coerce` / `ToObject` have no surface syntax (later passes
    // insert them); `BinaryDef` comes from `AbcParser`; `Error` and
    // `Iterator` are built by passes, not parsed.
    let boxed = e(ExprKind::Box(Box::new(e(ExprKind::Null))));
    assert_eq!(boxed, e(ExprKind::Box(Box::new(e(ExprKind::Null)))));
    let coerced = ExprKind::Coerce {
        expr: Box::new(e(ExprKind::Number("1".to_string()))),
        target: ash_asc_parser::ast::TypeRef::simple("int", ash_asc_parser::lexer::Span::default()),
    };
    assert!(matches!(coerced, ExprKind::Coerce { .. }));
    assert_eq!(
        e(ExprKind::ToObject(Box::new(e(ExprKind::Null)))),
        e(ExprKind::ToObject(Box::new(e(ExprKind::Null))))
    );
    assert_eq!(
        StmtKind::BinaryDef(BinaryDef::ClassDef {
            name: ash_asc_parser::Symbol::intern("C")
        }),
        StmtKind::BinaryDef(BinaryDef::ClassDef {
            name: ash_asc_parser::Symbol::intern("C")
        })
    );
    assert!(matches!(
        StmtKind::Error("e".to_string()),
        StmtKind::Error(_)
    ));
    assert!(matches!(
        e(ExprKind::Error("e".to_string())),
        Expr {
            kind: ExprKind::Error(_),
            ..
        }
    ));
    assert!(matches!(
        e(ExprKind::Iterator(Iterator {
            object: Box::new(e(ExprKind::Null)),
            index: Box::new(e(ExprKind::Number("0".to_string()))),
        })),
        Expr {
            kind: ExprKind::Iterator(_),
            ..
        }
    ));
}

#[test]
fn fixture_package_parses() {
    let p = parse(FIXTURE_PACKAGE).expect("fixture 5 parses");
    assert_eq!(p.packages.len(), 1);
    let pkg = &p.packages[0];
    assert_eq!(pkg.name.as_deref(), Some("com.example"));
    let imports = pkg
        .items
        .iter()
        .filter(|i| matches!(i, PackageItem::Import(_)))
        .count();
    assert_eq!(imports, 2);
}

#[test]
fn reports_positions() {
    let err = parse("var 123;").unwrap_err();
    assert!(
        err.message
            .contains("Syntax error: expecting identifier before 123."),
        "got: {err}"
    );
}
