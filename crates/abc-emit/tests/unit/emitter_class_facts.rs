//! Dual-run proof for facts-driven same-file class tables
//! (R5 classes slice): emission with the semantics
//! lowering's class facts must be byte-identical to the AST-scan
//! fallback across inheritance, interface receivers, dynamic
//! classes, typed receivers, user-namespace members, nested
//! classes and accessors.

use ash_abc_emit::Emitter;
use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::Resolver;

fn emit(src: &str, facts: bool) -> Vec<u8> {
    let program = parse(src).expect("fixture parses");
    let mut emitter = Emitter::new();
    if facts {
        let mut resolver = Resolver::new();
        resolver.add_source("test.as", &program);
        let lowering = resolver.lowering(None, None);
        emitter.set_import_facts(lowering.imports);
        emitter.set_class_facts(lowering.classes);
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
fn inheritance_chain_matches_scan() {
    dual_run(
        r"
        package p {
            public class Base {
                public var n:int;
                public function baseMethod():void {}
            }
            public class Sub extends Base {
                public function run():void {
                    this.baseMethod();
                    this.n = 3;
                }
            }
        }
        ",
    );
}

#[test]
fn interface_receiver_matches_scan() {
    dual_run(
        r"
        package p {
            public interface I {
                function m():void;
                function get v():int;
            }
            public class C implements I {
                public function m():void {}
                public function get v():int { return 1; }
            }
            public class T {
                public var x:I;
                public function run():void { x.m(); var n:int = x.v; }
            }
        }
        ",
    );
}

#[test]
fn dynamic_class_matches_scan() {
    dual_run(
        r"
        package p {
            dynamic public class D {
                public var known:int;
            }
            public class T {
                public var d:D;
                public function run():void { d.anything = 1; d.known = 2; }
            }
        }
        ",
    );
}

#[test]
fn typed_field_receiver_matches_scan() {
    dual_run(
        r"
        package p {
            public class W {
                public function paint():void {}
                public var size:int;
            }
            public class T {
                public var w:W;
                public function run():void { w.paint(); w.size = 4; }
            }
        }
        ",
    );
}

#[test]
fn inherited_int_field_increment_matches_scan() {
    dual_run(
        r#"
        package p {
            public class Base {
                public var count:int;
                public var label:String;
            }
            public class Sub extends Base {
                public function run():void { this.count++; this.label += "!"; }
            }
        }
        "#,
    );
}

#[test]
fn accessor_and_user_namespace_members_match_scan() {
    dual_run(
        r#"
        package p {
            public class Base {
                private var _v:int;
                public namespace peek = "urn:peek";
                public function get v():int { return _v; }
                public function set v(x:int):void { _v = x; }
                peek function secret():void {}
            }
            public class Sub extends Base {
                public function run():void {
                    this.v = this.v + 1;
                    this.secret();
                }
            }
        }
        "#,
    );
}

#[test]
fn nested_class_members_match_scan() {
    dual_run(
        r"
        package p {
            public class Outer {
                public class Inner {
                    public function hi():void {}
                }
                public function make():void { var i:Inner = new Inner(); i.hi(); }
            }
            public class Sub extends Outer {
                public function run():void { var i:Inner; }
            }
        }
        ",
    );
}

#[test]
fn duplicate_definition_first_wins_matches_scan() {
    // Invalid AS3 (duplicate definition) but the emitter tolerates
    // it: the same-file index keeps the FIRST definition's members
    // in both paths (records preserve both; inserts are first-wins).
    dual_run(
        r"
        package p {
            public class W {
                public function first():void {}
            }
            public class W {
                public function second():void {}
            }
            public class T {
                public var w:W;
                public function run():void { w.first(); }
            }
        }
        ",
    );
}

#[test]
fn census_from_facts_rows_match_expected() {
    // Cross-unit census from facts (cross_refs slice):
    // packaged definitions only, member names as a set, printed
    // base heads — the rows the former AST-walk census produced.
    let src = r"
        package p {
            dynamic public class W extends Base {
                public var n:int;
                public function m():void {}
                public function get g():int { return n; }
                public function set g(x:int):void {}
                public class Inner {}
                public interface Nested {}
            }
            public interface I extends J {
                function im():void;
                function get v():int;
            }
        }
        package {
            public class Def {
                public function Def():void {}
            }
        }
        class Outside {
            function fo():void {}
        }
        ";
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    let rows =
        ash_abc_emit::emitter::class_census_from_facts(&resolver.lowering(None, None).classes);
    let members = |names: &[&str]| {
        names
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<std::collections::HashSet<_>>()
    };
    assert_eq!(
        rows,
        [
            ash_abc_emit::emitter::ClassCensus {
                dotted: "p.W".to_string(),
                dynamic: true,
                base: Some("Base".to_string()),
                members: members(&["n", "m", "g", "Inner", "Nested"]),
                interface: false,
                iface_bases: Vec::new(),
            },
            ash_abc_emit::emitter::ClassCensus {
                dotted: "p.I".to_string(),
                dynamic: false,
                base: None,
                members: members(&["im", "v"]),
                interface: true,
                iface_bases: vec!["J".to_string()],
            },
            ash_abc_emit::emitter::ClassCensus {
                dotted: "Def".to_string(),
                dynamic: false,
                base: None,
                members: members(&["Def"]),
                interface: false,
                iface_bases: Vec::new(),
            },
        ]
    );
}

#[test]
fn outside_and_packaged_same_short_name_matches_scan() {
    // Scan indexes outside-`package` definitions first; the var
    // type in `b` resolves to the outside `Widget` (first-match),
    // so `fo()` is the static call shape in both paths.
    dual_run(
        r"
        package a {
            public class Widget {
                public function fa():void {}
            }
        }
        package b {
            public class T {
                public var w:Widget;
                public function run():void { w.fo(); }
            }
        }
        class Widget {
            function fo():void {}
        }
        ",
    );
}
