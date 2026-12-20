//! Assignment to a getter-only property (`kError_PropertyIsReadOnly`,
//! 1059): member stores, bare/`this.` stores in the defining class,
//! static traits, nested receiver chains, and the silent shapes
//! (setter present, split accessors, dynamic receivers, `with`
//! bodies). Mirrors `ConstantEvaluator.java:973-1004` (set slot
//! absent, get slot present) as probed against the reference
//! binary — see `assign_readonly.rs`.

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{Resolution, Resolver};
use ash_asc_semantics::typed::SharedTables;

fn resolve_one(src: &str) -> Resolution {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.finish()
}

/// `(line, message)` for every error, sorted for stable compares
/// across the finish-time use groups.
fn errors(resolution: &Resolution) -> Vec<(u32, String)> {
    let mut out: Vec<(u32, String)> = resolution
        .errors()
        .map(|d| (d.span.line, d.message.clone()))
        .collect();
    out.sort();
    out
}

const READ_ONLY: &str = "Property is read-only.";

#[test]
fn member_assignment_to_getter_only_errors_setter_and_field_stay_silent() {
    let resolution = resolve_one(
        r"
            package {
                public class Widget {
                    public function get ro():String { return 'r'; }
                    private var _rw:String;
                    public function get rw():String { return _rw; }
                    public function set rw(v:String):void { _rw = v; }
                    public var field:String;
                }
                public class T {
                    public function run(w:Widget):void {
                        w.ro = 'x';
                        w.rw = 'y';
                        w.field = 'z';
                        w.ro += 'q';
                    }
                }
            }
        ",
    );
    // Plain and compound stores each report once (reference).
    assert_eq!(
        errors(&resolution),
        vec![(12, READ_ONLY.to_string()), (15, READ_ONLY.to_string())],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn this_and_bare_stores_in_defining_class_error() {
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    public function get ro():String { return 'r'; }
                    public function a():void { this.ro = 'x'; }
                    public function b():void { ro = 'y'; }
                    public function c():void { ro += 'z'; }
                }
            }
        ",
    );
    // `this.ro`: read-only alone. Bare `ro =` / `ro +=`: the
    // inaccessible instance-scope access plus read-only, once each.
    assert_eq!(
        errors(&resolution),
        vec![
            (5, READ_ONLY.to_string()),
            (
                6,
                "Attempted access of inaccessible property ro through a reference with static type T."
                    .to_string()
            ),
            (6, READ_ONLY.to_string()),
            (
                7,
                "Attempted access of inaccessible property ro through a reference with static type T."
                    .to_string()
            ),
            (7, READ_ONLY.to_string()),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn static_getter_only_assignment_errors_setter_stays_silent() {
    let resolution = resolve_one(
        r"
            package {
                public class Helper {
                    public static function get sro():String { return 'r'; }
                    private static var _srw:String;
                    public static function get srw():String { return _srw; }
                    public static function set srw(v:String):void { _srw = v; }
                }
                public class T {
                    public function run():void {
                        Helper.sro = 'x';
                        Helper.srw = 'y';
                    }
                }
            }
        ",
    );
    assert_eq!(errors(&resolution), vec![(11, READ_ONLY.to_string())]);
}

#[test]
fn nested_chain_final_getter_only_errors_object_receiver_stays_silent() {
    let resolution = resolve_one(
        r"
            package {
                public class Inner {
                    public function get ro():String { return 'r'; }
                }
                public class Holder {
                    public var inner:Inner;
                    public function get roObj():Object { return null; }
                }
                public class T {
                    public function run(h:Holder):void {
                        h.inner.ro = 'x';
                        h.roObj.anything = 'y';
                        new Inner().ro = 'z';
                    }
                }
            }
        ",
    );
    // `roObj` returns `Object`: the final segment's receiver is
    // dynamic, so the store stays silent (the `@{rep.currentItem.v}`
    // shape). `new Inner()` reports like a typed local.
    assert_eq!(
        errors(&resolution),
        vec![(12, READ_ONLY.to_string()), (14, READ_ONLY.to_string())]
    );
}

#[test]
fn inherited_getter_only_assignment_errors() {
    let resolution = resolve_one(
        r"
            package {
                public class Base {
                    public function get ro():String { return 'r'; }
                }
                public class Sub extends Base {}
                public class T {
                    public function run(s:Sub):void { s.ro = 'x'; }
                }
            }
        ",
    );
    assert_eq!(errors(&resolution), vec![(8, READ_ONLY.to_string())]);
}

#[test]
fn split_accessors_across_hierarchy_stay_writable() {
    // Reference-probed exit 0: the setter slot in the base makes
    // the subclass getter-only property assignable.
    let resolution = resolve_one(
        r"
            package {
                public class Base {
                    private var _x:String;
                    public function set x(v:String):void { _x = v; }
                }
                public class Sub extends Base {
                    public function get x():String { return 'x'; }
                }
                public class T {
                    public function run(s:Sub):void { s.x = 'v'; }
                }
            }
        ",
    );
    assert!(
        resolution.errors().next().is_none(),
        "errors: {:?}",
        resolution.errors().collect::<Vec<_>>()
    );
}

#[test]
fn dynamic_and_xml_receivers_stay_silent() {
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    public var o:Object;
                    public var x:XML;
                    public function run():void {
                        o.ro = 'x';
                        o.anything = 1;
                        x.foo = 'y';
                        x.nodeKind = 'element';
                    }
                }
            }
        ",
    );
    assert!(
        resolution.errors().next().is_none(),
        "errors: {:?}",
        resolution.errors().collect::<Vec<_>>()
    );
}

#[test]
fn with_body_and_increment_stay_silent() {
    let resolution = resolve_one(
        r"
            package {
                public class Widget {
                    public function get ro():String { return 'r'; }
                }
                public class T {
                    public function run(w:Widget, o:Object):void {
                        with (o) { w.ro = 'x'; }
                        w.ro++;
                    }
                }
            }
        ",
    );
    // `with` resolves dynamically; `++` is the invalid-increment
    // diagnostic family, never the read-only store check.
    assert!(
        !resolution
            .diagnostics
            .iter()
            .any(|d| d.message.contains("read-only")),
        "diagnostics: {:?}",
        resolution.diagnostics
    );
}

#[test]
fn cross_unit_getter_only_assignment_errors_via_shared_tables() {
    // The generated-document shape: the receiver type lives in a
    // sibling unit / SWC table, joined through `ClassCatalog`.
    let src_a = r"
            package p {
                public class Widget {
                    public function get ro():String { return 'r'; }
                    private var _rw:String;
                    public function get rw():String { return _rw; }
                    public function set rw(v:String):void { _rw = v; }
                }
            }
    ";
    let src_b = r"
            package q {
                import p.Widget;
                public class T {
                    public function run(w:Widget):void {
                        w.ro = 'x';
                        w.rw = 'y';
                    }
                }
            }
    ";
    let mut ra = Resolver::new();
    ra.add_source("A.as", &parse(src_a).unwrap());
    let mut shared = SharedTables::new();
    shared.insert_resolution(&ra.finish());
    let mut rb = Resolver::new();
    rb.add_source("B.as", &parse(src_b).unwrap());
    let joined = rb.finish_with_catalog(Some(&shared), Some(&shared));
    let readonly: Vec<_> = joined.errors().filter(|d| d.message == READ_ONLY).collect();
    assert_eq!(
        readonly.len(),
        1,
        "errors: {:?}",
        joined.errors().collect::<Vec<_>>()
    );
    assert_eq!(joined.errors().count(), 1);
}

#[test]
fn untyped_locals_stay_silent_declared_locals_error() {
    // Reference-probed: the slot lookup keys on the declared
    // static type, so flow-inferable untyped locals (`var u = h`,
    // `var n = new Holder()`, assign-after) stay silent while the
    // explicitly typed local reports.
    let resolution = resolve_one(
        r"
            package {
                public class Inner {
                    public function get ro():String { return 'r'; }
                }
                public class Holder {
                    public var inner:Inner;
                }
                public class T {
                    public function run(h:Holder):void {
                        var u = h;
                        u.inner.ro = 'x';
                        var n = new Holder();
                        n.inner.ro = 'x';
                        var a;
                        a = h;
                        a.inner.ro = 'x';
                        var t:Holder = h;
                        t.inner.ro = 'x';
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![(19, READ_ONLY.to_string())],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn cast_and_callcast_receivers_error_object_cast_stays_silent() {
    // `(x as T).ro`, `T(x).ro`, and `(x as Holder).inner.ro` type
    // the receiver as the cast target (reference read-only);
    // an `Object` cast and a plain function-call result stay
    // silent.
    let resolution = resolve_one(
        r"
            package {
                public class Inner {
                    public function get ro():String { return 'r'; }
                }
                public class Holder {
                    public var inner:Inner;
                }
                public class T {
                    public function makeInner():Inner { return null; }
                    public function run(h:Holder):void {
                        (h.inner as Inner).ro = 'x';
                        Inner(h.inner).ro = 'x';
                        (h as Holder).inner.ro = 'x';
                        (h.inner as Object).ro = 'x';
                        makeInner().ro = 'x';
                        (h.inner).ro = 'x';
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (12, READ_ONLY.to_string()),
            (13, READ_ONLY.to_string()),
            (14, READ_ONLY.to_string()),
            (17, READ_ONLY.to_string())
        ],
        "{:?}",
        resolution.diagnostics
    );
}
