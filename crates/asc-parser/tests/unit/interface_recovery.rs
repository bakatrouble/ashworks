//! Interface-body directive fallback (FLEX-7 slice 5): Java parses
//! interface bodies as general `parseBlock` directives
//! (`Parser.java:3519`, `:4193`, `:3476-3493`); non-signature starts
//! route through the class-body directive machinery. Vecs probed vs `mxmlc`.

use asc_parser::ast::{InterfaceMember, Stmt, StmtKind};
// Handwritten-parser oracle: these cases pin the reference recovery
// cascades not yet ported to the Chumsky default.
use asc_parser::parser::{parse, parse_all};

/// `parse_all` diagnostics as `"line:col message"` strings.
fn errs(src: &str) -> Vec<String> {
    parse_all(src)
        .expect_err("must fail")
        .iter()
        .map(|e| format!("{}:{} {}", e.line, e.column, e.message))
        .collect()
}

fn expect(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|l| (*l).to_string()).collect()
}

fn wrap_iface(body: &str) -> String {
    format!("package {{\npublic interface Main {{\n{body}\n}}\n}}\n")
}

fn wrap_class(body: &str) -> String {
    format!("package {{\npublic class Main {{\n{body}\n}}\n}}\n")
}

fn iface_members(src: &str) -> Vec<InterfaceMember> {
    let prog = parse_all(src).expect("must parse");
    for pkg in &prog.packages {
        for item in &pkg.items {
            if let asc_parser::ast::PackageItem::Stmt(s) = item
                && let StmtKind::Interface(def) = &s.kind
            {
                return def.members.clone();
            }
        }
    }
    panic!("no interface in {src:?}");
}

#[test]
fn iface_void_label_reports_label_error() {
    // Java `parseLabeledOrExpressionStatement`: expression list then
    // `:` with a non-label head -> LabelIsNotIdentifier at the colon.
    let src = wrap_iface("void a():void;\nfunction b():void;");
    assert_eq!(
        errs(&src),
        expect(&["3:9 Label must be a simple identifier."])
    );
    let single = parse(&src).expect_err("must fail");
    assert_eq!(
        (single.line, single.column, single.message.as_str()),
        (3, 9, "Label must be a simple identifier.")
    );
    // Same machinery in a class body (existing machinery, now exact).
    let class_src = wrap_class("void a():void;\npublic function b():void {}");
    assert_eq!(
        errs(&class_src),
        expect(&["3:9 Label must be a simple identifier."])
    );
}

#[test]
fn iface_at_garbage_uses_directive_machinery() {
    // `@` starts an attribute-temp expression; the machinery's gated
    // directive-end path reports the colon, then its
    // `skip_to_match(RIGHTBRACE)` consumes the first `}` — here the
    // interface close (no `{}` intervenes), so the following bad
    // signature's cascade is lost and one close-expect lands at EOF.
    // Machinery-shared with class bodies (control below, where the
    // `{}` stops the skip and the next member reports normally).
    // Reference instead label-errors at the colon and keeps the
    // signature cascade (documented divergence).
    let src = wrap_iface("@ function a():void;\nfunction b(y:Vector.<):void;");
    assert_eq!(
        errs(&src),
        expect(&[
            "3:3 Syntax error: expecting identifier before function.",
            "3:15 Syntax error: expecting rightbrace before colon.",
            "7:1 Syntax error: expecting rightbrace before end of program.",
        ])
    );
    let single = parse(&src).expect_err("must fail");
    assert_eq!(
        (single.line, single.column, single.message.as_str()),
        (3, 3, "Syntax error: expecting identifier before function.")
    );
    let class_src = wrap_class("@ function a():void {}\npublic function b():void { var y@ = ; }");
    assert_eq!(
        errs(&class_src),
        expect(&[
            "3:3 Syntax error: expecting identifier before function.",
            "3:15 Syntax error: expecting rightbrace before colon.",
            "4:33 Syntax error: expecting semicolon before atsign.",
        ])
    );
}

fn first_init_stmt(src: &str) -> Stmt {
    let members = iface_members(src);
    assert_eq!(members.len(), 2, "src: {src}");
    match &members[0] {
        InterfaceMember::Init(stmts) => stmts.first().cloned().expect("init stmt"),
        InterfaceMember::Method { .. } => panic!("expected Init member"),
    }
}

#[test]
fn iface_expr_and_label_members_accepted() {
    // Java parser accepts these in interface bodies (reference exit 0).
    assert!(matches!(
        &first_init_stmt(&wrap_iface("trace(1);\nfunction b():void;")).kind,
        StmtKind::Expr(_)
    ));
    assert!(matches!(
        &first_init_stmt(&wrap_iface("outer: trace(1);\nfunction b():void;")).kind,
        StmtKind::Labeled { label, .. } if label == "outer"
    ));
    assert!(matches!(
        &first_init_stmt(&wrap_iface(";\nfunction b():void;")).kind,
        StmtKind::Empty
    ));
    assert!(matches!(
        &first_init_stmt(&wrap_iface("[Bindable] trace(1);\nfunction b():void;")).kind,
        StmtKind::Expr(_)
    ));
}

#[test]
fn iface_var_members_accepted_at_parse_layer() {
    // Java parser accepts `var` members; the reference reports only
    // the compile-stage "Variable declarations are not permitted in
    // interfaces", so acceptance here is the parse layer's contract.
    for body in ["var x:int;", "public var x:int;"] {
        assert!(matches!(
            &first_init_stmt(&wrap_iface(&format!("{body}\nfunction b():void;"))).kind,
            StmtKind::Var(_)
        ));
    }
}

#[test]
fn iface_fallback_then_bad_sig_resyncs() {
    // Fallback members parse clean; the following bad signature
    // cascades exactly as in slice 2 (recorded inline, sig loop
    // resyncs at the interface close).
    for src in [
        wrap_iface("trace(1);\nfunction b(y:Vector.<):void;"),
        wrap_iface("var x:int;\nfunction b(y:Vector.<):void;"),
    ] {
        assert_eq!(
            errs(&src),
            expect(&[
                "4:22 Syntax error: expecting identifier before rightparen.",
                "5:1 Syntax error: expecting greaterthan before rightbrace.",
                "5:1 Syntax error: expecting rightparen before rightbrace.",
            ]),
            "src: {src}"
        );
    }
}

#[test]
fn iface_metadata_block_fallback() {
    let src = wrap_iface("[Bindable] { var x@ = ; }\nfunction b():void;");
    assert_eq!(
        errs(&src),
        expect(&["3:19 Syntax error: expecting semicolon before atsign."])
    );
}

#[test]
fn iface_attr_before_non_definition_reports_attribute_error() {
    // First diagnostic is the Java definition-keyword error
    // (Parser.java:4370). The reference then breaks the directive
    // list (null directive -> rightbrace error at the `;`); the
    // port resyncs at the enclosing package loop instead, so its
    // vector stops at the attribute error (documented divergence).
    let src = wrap_iface("public void a():void;\nfunction b():void;");
    let single = parse(&src).expect_err("must fail");
    assert_eq!(
        (single.line, single.column, single.message.as_str()),
        (
            3,
            8,
            "Syntax error: expected a definition keyword (such as function) after attribute public, not void."
        )
    );
    assert_eq!(
        errs(&src),
        expect(&[
            "3:8 Syntax error: expected a definition keyword (such as function) after attribute public, not void."
        ])
    );
}

#[test]
fn valid_interface_signatures_unchanged() {
    // Controls: methods, function get/set, metadata sig, generic
    // param, ctor-named sig — reference exit 0, port parse Ok.
    let src = wrap_iface(
        "function a(x:int):void;\nfunction get x():int;\nfunction set x(v:int):void;\n[Bindable] function m():void;\nfunction g(x:Vector.<int>):void;\nfunction Main():void;",
    );
    let members = iface_members(&src);
    assert_eq!(members.len(), 6);
    assert!(
        members
            .iter()
            .all(|m| matches!(m, InterfaceMember::Method { .. }))
    );
    // Bad signature followed by good one: slice-2 cascade unchanged.
    let src = wrap_iface("function a(x:Vector.<):void;\nfunction ok():void;");
    assert_eq!(
        errs(&src),
        expect(&[
            "3:22 Syntax error: expecting identifier before rightparen.",
            "4:1 Syntax error: expecting greaterthan before function.",
            "5:1 Syntax error: expecting rightparen before rightbrace.",
        ])
    );
}
