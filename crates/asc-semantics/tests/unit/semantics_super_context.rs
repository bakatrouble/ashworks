//! `super` outside class instance methods
//! (`kError_InvalidSuperExpression` 1006, `FlowAnalyzer.java:
//! 5791-5802`) and `super()` statements outside constructors
//! (1007, `:5815-5851`).
//!
//! Reference-probed contexts: static methods/accessors
//! (`error_this`), anonymous nested closures (`global_this`,
//! re-evaluated at `:2474`), and package level are invalid;
//! instance members, constructors, member initializers, and
//! named nested definitions inside instance members are valid.
//! Value-position `super` reports twice in class contexts
//! (GET-expression evaluation), store/call-base once; package
//! level and named definitions inheriting invalidity report once.

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{Resolution, Resolver};
use ash_asc_semantics::typed::SharedTables;

fn resolve_one(src: &str) -> Resolution {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.finish()
}

fn errors(resolution: &Resolution) -> Vec<(u32, String)> {
    let mut out: Vec<(u32, String)> = resolution
        .errors()
        .map(|d| (d.span.line, d.message.clone()))
        .collect();
    out.sort();
    out
}

const SUPER_EXPR: &str = "A super expression can be used only inside class instance methods.";
const SUPER_STMT: &str = "A super statement can be used only inside class instance constructors.";

fn super_errors(resolution: &Resolution) -> Vec<(u32, String)> {
    errors(resolution)
        .into_iter()
        .filter(|(_, m)| m == SUPER_EXPR || m == SUPER_STMT)
        .collect()
}

#[test]
fn static_member_super_context_counts_by_position() {
    let resolution = resolve_one(
        r"package helpers {
    public class Base {
        public var field:int;
        public var inner:Base;
        public function meth():void {}
    }
    public class Sub extends Base {
        public static function t():void {
            var a:int = super.field;
            super.field = 1;
            super.meth();
            var b:Object = super;
            super.inner.field = 1;
            super.field++;
        }
        public static function get g():int {
            var c:int = super.field;
            return c;
        }
    }
}",
    );
    assert_eq!(
        super_errors(&resolution),
        vec![
            (9, SUPER_EXPR.to_string()),
            (9, SUPER_EXPR.to_string()),
            (10, SUPER_EXPR.to_string()),
            (11, SUPER_EXPR.to_string()),
            (12, SUPER_EXPR.to_string()),
            (12, SUPER_EXPR.to_string()),
            (13, SUPER_EXPR.to_string()),
            (14, SUPER_EXPR.to_string()),
            (17, SUPER_EXPR.to_string()),
            (17, SUPER_EXPR.to_string()),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn instance_and_initializer_super_contexts_are_valid() {
    let resolution = resolve_one(
        r"package helpers {
    public class Base {
        public var field:int;
    }
    public class Sub extends Base {
        public static var sx:int = super.field;
        public var ix:int = super.field;
        public function Sub() {
            var a:int = super.field;
            super();
        }
        public function run():void {
            var b:int = super.field;
            super.field = 1;
            function named():int { return super.field; }
            var c:int = named();
        }
    }
}",
    );
    let relevant: Vec<(u32, String)> = errors(&resolution)
        .into_iter()
        .filter(|(_, m)| m == SUPER_EXPR || m == SUPER_STMT)
        .collect();
    assert_eq!(
        relevant,
        Vec::<(u32, String)>::new(),
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn nested_closure_and_named_nested_super_contexts() {
    let resolution = resolve_one(
        r"package helpers {
    public class Base { public var field:int; }
    public class Sub extends Base {
        public function inst():void {
            var g:Function = function():void { var x:int = super.field; };
        }
        public static function stat():void {
            var g:Function = function():void { var x:int = super.field; };
            function named():int { return super.field; }
            var y:int = named();
        }
    }
}",
    );
    assert_eq!(
        super_errors(&resolution),
        vec![
            (5, SUPER_EXPR.to_string()),
            (5, SUPER_EXPR.to_string()),
            (8, SUPER_EXPR.to_string()),
            (8, SUPER_EXPR.to_string()),
            (9, SUPER_EXPR.to_string()),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn package_level_super_context_reports_once() {
    let named = resolve_one(
        r"package helpers {
    function g():int { return super.field; }
}",
    );
    assert_eq!(
        super_errors(&named),
        vec![(2, SUPER_EXPR.to_string())],
        "{:?}",
        named.diagnostics
    );

    let bare = resolve_one(
        r"package helpers {
    var x:Object = super;
}",
    );
    assert_eq!(
        super_errors(&bare),
        vec![(2, SUPER_EXPR.to_string())],
        "{:?}",
        bare.diagnostics
    );

    let closure = resolve_one(
        r"package helpers {
    var g:Function = function():int { return super.field; };
}",
    );
    assert_eq!(
        super_errors(&closure),
        vec![(2, SUPER_EXPR.to_string())],
        "{:?}",
        closure.diagnostics
    );
}

#[test]
fn super_statement_valid_only_in_direct_constructor() {
    let resolution = resolve_one(
        r"package helpers {
    public class Base { public var field:int; }
    public class Sub extends Base {
        public function Sub() { super(); }
        public function inst():void { super(); }
        public static function stat():void { super(); }
    }
}",
    );
    assert_eq!(
        super_errors(&resolution),
        vec![(5, SUPER_STMT.to_string()), (6, SUPER_STMT.to_string())],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn compound_slot_null_stores_report_load_and_store() {
    // General compound rule (watch42): slot-null compounds report
    // the GET and SET evaluations (×2 in a plain `.as` unit; the
    // MXML log adapter collapses the pair in generated units);
    // const/read-only/method compounds report the store once.
    let resolution = resolve_one(
        r"package helpers {
    public class Holder {
        public var field:int;
        public const K:int = 1;
        public function get ro():String { return 'r'; }
        public function meth():void {}
        public static const SK:int = 2;
        private var priv:int;
        protected var prot:int;
        public var inner:Inner;
    }
    public class Inner { public var field:int; }
    public class Sub extends Holder {
        public function run(h:Holder):void {
            h.nosuch += 1;
            h.priv += 1;
            h.SK += 1;
            Holder.field += 1;
            h.prot += 1;
            h.K += 1;
            h.ro += 'x';
            h.meth += 1;
            h.nosuch = 1;
            this.inner.nosuch = 1;
            this.inner.nosuch += 1;
        }
    }
}",
    );
    let all = errors(&resolution);
    let count = |line: u32, needle: &str| {
        all.iter()
            .filter(|(l, m)| *l == line && m.contains(needle))
            .count()
    };
    assert_eq!(
        count(15, "possibly undefined property nosuch"),
        2,
        "{all:?}"
    );
    assert_eq!(count(16, "inaccessible property priv"), 2, "{all:?}");
    assert_eq!(count(17, "possibly undefined property SK"), 2, "{all:?}");
    assert_eq!(count(18, "possibly undefined property field"), 2, "{all:?}");
    assert_eq!(count(19, "inaccessible property prot"), 2, "{all:?}");
    assert_eq!(count(20, "specified as constant"), 1, "{all:?}");
    assert_eq!(count(21, "read-only"), 1, "{all:?}");
    assert_eq!(
        count(22, "Illegal assignment to function meth"),
        1,
        "{all:?}"
    );
    assert_eq!(
        count(23, "possibly undefined property nosuch"),
        1,
        "{all:?}"
    );
    assert_eq!(
        count(24, "possibly undefined property nosuch"),
        1,
        "{all:?}"
    );
    assert_eq!(
        count(25, "possibly undefined property nosuch"),
        2,
        "{all:?}"
    );
}

#[test]
fn cross_unit_class_form_compound_reports_load_and_store() {
    // `Holder.field += …` with the class head unbound in the
    // storing unit (same-package sibling, no import): the whole
    // target is a qualified chain in-unit, yet the compound load
    // side still reports (reference-probed ×2 live).
    let src_holder = r"
            package q {
                public class Holder {
                    public var field:int;
                }
            }
    ";
    let src_t = r"
            package q {
                public class T {
                    public function run():void {
                        Holder.field += 1;
                        Holder.field = 1;
                    }
                }
            }
    ";
    let mut shared = SharedTables::new();
    let mut resolver = Resolver::new();
    resolver.add_source("sib.as", &parse(src_holder).unwrap());
    shared.insert_resolution(&resolver.finish());
    let mut rt = Resolver::new();
    rt.add_source("T.as", &parse(src_t).unwrap());
    let joined = rt.finish_with_catalog(Some(&shared), Some(&shared));
    let all: Vec<(u32, String)> = joined
        .errors()
        .map(|d| (d.span.line, d.message.clone()))
        .collect();
    let hits: Vec<&(u32, String)> = all
        .iter()
        .filter(|(_, m)| m.contains("possibly undefined property field"))
        .collect();
    assert_eq!(hits.len(), 3, "errors: {all:?}");
}
