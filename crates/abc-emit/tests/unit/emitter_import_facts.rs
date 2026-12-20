//! Dual-run proof for facts-driven import tables (R5
//! imports slice): emission with the semantics lowering's import
//! facts must be byte-identical to the AST-scan fallback, across
//! packaged, absorbed, statements-only, multi-package and
//! class-body import shapes.

use ash_abc_emit::Emitter;
use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::Resolver;

fn emit(src: &str, facts: bool) -> Vec<u8> {
    let program = parse(src).expect("fixture parses");
    let mut emitter = Emitter::new();
    if facts {
        let mut resolver = Resolver::new();
        resolver.add_source("test.as", &program);
        emitter.set_import_facts(resolver.lowering(None, None).imports);
    }
    emitter.emit_program(&program).expect("fixture emits");
    emitter.finish()
}

fn dual_run(src: &str) {
    let scan = emit(src, false);
    let facts = emit(src, true);
    assert_eq!(scan, facts, "facts emission diverges from scan for:\n{src}");
}

#[test]
fn packaged_imports_match_scan() {
    dual_run(
        r"
        package p.q {
            import a.b.Widget;
            import a.util.*;
            import Top;
            import a.b.Widget;
            public class T {
                public var w:Widget;
                public function m():void { var t:Top; }
            }
        }
        ",
    );
}

#[test]
fn absorbed_outside_package_imports_match_scan() {
    // Single package + outside statements: outside imports absorb
    // innermost-first (they win the duplicate `Widget` entry).
    dual_run(
        r"
        package p {
            import second.Widget;
            public class T {
                public var w:Widget;
            }
        }
        import first.Widget;
        var top:Widget;
        ",
    );
}

#[test]
fn statements_only_imports_match_scan() {
    dual_run(
        r"
        import a.b.Widget;
        import a.util.*;
        function f():void { var w:Widget; }
        var top:Widget;
        ",
    );
}

#[test]
fn multi_package_imports_match_scan() {
    dual_run(
        r"
        package p.one {
            import a.b.Widget;
            public class A { public var w:Widget; }
        }
        package p.two {
            import a.c.Gadget;
            import a.b.Widget;
            public class B {
                public var g:Gadget;
                public var w:Widget;
            }
        }
        ",
    );
}

#[test]
fn class_body_imports_match_scan() {
    // Class-body explicit import renames the type reference inside
    // the class; the wildcard joins the class scope set; the bare
    // class-reference statement drops from `$cinit` by the same
    // explicit-import census in both paths.
    dual_run(
        r"
        package p {
            import outer.pkg.Shared;
            public class Bar { public static var counter:int = 7; }
            public class T {
                import inner.pkg.Widget;
                import inner.wild.*;
                Bar;
                public var w:Widget;
                public var s:Shared;
                public function m():void { var x:Widget; }
            }
        }
        ",
    );
}

#[test]
fn facts_are_consumed_once() {
    // A second emission without re-supplying facts falls back to
    // the scan (identical bytes either way).
    let src = "package p { import a.b.Widget; public class T { public var w:Widget; } }";
    let program = parse(src).expect("fixture parses");
    let mut emitter = Emitter::new();
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    emitter.set_import_facts(resolver.lowering(None, None).imports);
    emitter.emit_program(&program).expect("first emits");
    let first = emitter.finish();
    let mut emitter = Emitter::new();
    emitter.emit_program(&program).expect("second emits");
    assert_eq!(first, emitter.finish());
}
