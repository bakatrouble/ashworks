//! Assignment to a defined function (`kError_AssignmentToDefinedFunction`,
//! 1168) and defined class (1188): `ConstantEvaluator.java:935-998`.
//!
//! A store whose SET slot is a defined function (a method trait) or
//! whose GET slot is a defined function with no setter reports
//! `Illegal assignment to function <name>.` through every receiver
//! form (member, class, `super`, `this`, nested, cast). Bare stores
//! inside the enclosing class pair it with the inaccessible
//! instance-scope error (`:1286-1292`). Null-initialized
//! `Function`/`Class` consts take the same branches at declaration
//! and store; other initializers stay silent (reference-probed).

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

fn fn_assign(name: &str) -> String {
    format!("Illegal assignment to function {name}.")
}

fn inaccessible(name: &str, ty: &str) -> String {
    format!(
        "Attempted access of inaccessible property {name} through a reference with static type {ty}."
    )
}

const READ_ONLY: &str = "Property is read-only.";

#[test]
fn method_stores_report_defined_function_through_every_receiver() {
    let resolution = resolve_one(
        r"package helpers {
    public class Holder {
        public var field:int;
        public var fnVar:Function;
        public function meth():void {}
        public static function SM():void {}
        public var inner:Inner;
    }
    public class Inner {
        public function meth():void {}
    }
    public class Sub extends Holder {
        public function run(h:Holder):void {
            h.meth = null;
            h.meth += 1;
            Holder.SM = null;
            super.meth = null;
            this.meth = null;
            h.inner.meth = null;
            (h as Holder).meth = null;
            h.fnVar = null;
            h.field = 1;
        }
    }
}",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (14, fn_assign("meth")),
            (15, fn_assign("meth")),
            (16, fn_assign("SM")),
            (17, fn_assign("meth")),
            (18, fn_assign("meth")),
            (19, fn_assign("meth")),
            (20, fn_assign("meth")),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn staticness_mismatched_method_stores_stay_slot_null() {
    // A static method through an instance (and an instance method
    // through the class form) finds no slot at that staticness:
    // possibly-undefined, never the defined-function error.
    let resolution = resolve_one(
        r"package helpers {
    public class Holder {
        public function meth():void {}
        public static function SM():void {}
    }
    public class T {
        public function run(h:Holder):void {
            h.SM = null;
            Holder.meth = null;
            super.SM = null;
        }
    }
}",
    );
    let relevant: Vec<(u32, String)> = errors(&resolution)
        .into_iter()
        .filter(|(_, message)| message.contains("Illegal assignment to function"))
        .collect();
    assert_eq!(
        relevant,
        Vec::<(u32, String)>::new(),
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn bare_method_stores_pair_inaccessible_with_defined_function() {
    let resolution = resolve_one(
        r"package helpers {
    public class Base {
        public function meth():void {}
        public function get ro():String { return 'r'; }
    }
    public class Sub extends Base {
        public function bad():void { meth = null; }
        public function badCompound():void { meth += 1; }
    }
    public class Own {
        public function meth():void {}
        public function bad():void { meth = null; }
        public function badThis():void { this.meth = null; }
    }
}",
    );
    // Qualified display: enclosing class colon QName (the
    // reference points the inaccessible half at the enclosing
    // instance type).
    let _ = READ_ONLY;
    let relevant: Vec<(u32, String)> = errors(&resolution)
        .into_iter()
        .filter(|(_, message)| {
            message.contains("inaccessible property meth") || message == &fn_assign("meth")
        })
        .collect();
    assert_eq!(
        relevant,
        vec![
            (7, inaccessible("meth", "helpers:Sub")),
            (7, fn_assign("meth")),
            (8, inaccessible("meth", "helpers:Sub")),
            (8, fn_assign("meth")),
            (12, inaccessible("meth", "helpers:Own")),
            (12, fn_assign("meth")),
            (13, fn_assign("meth")),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn null_initialized_function_const_member_decl_and_store() {
    let resolution = resolve_one(
        r"package helpers {
    public class Holder {
        public const FF:Function = null;
        public function badThis():void { this.FF = null; }
        public function badBare():void { FF = null; }
    }
    public class T {
        public function run(h:Holder):void { h.FF = null; }
    }
}",
    );
    // Declaration (line 3) + same-unit stores report 1168; the
    // cross-class store through `h` reports too in-unit.
    let relevant: Vec<(u32, String)> = errors(&resolution)
        .into_iter()
        .filter(|(_, message)| message == &fn_assign("FF"))
        .collect();
    assert_eq!(
        relevant,
        vec![
            (3, fn_assign("FF")),
            (4, fn_assign("FF")),
            (5, fn_assign("FF")),
            (8, fn_assign("FF")),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn function_initialized_function_consts_stay_silent() {
    let resolution = resolve_one(
        r"package helpers {
    public class Holder {
        public const FF:Function = function():void {};
        public const FM:Function = meth;
        public function meth():void {}
    }
    public class T {
        public function run(h:Holder):void {
            h.FF = null;
            h.FM = null;
        }
    }
}",
    );
    let relevant: Vec<(u32, String)> = errors(&resolution)
        .into_iter()
        .filter(|(_, message)| message.contains("Illegal assignment"))
        .collect();
    assert_eq!(
        relevant,
        Vec::<(u32, String)>::new(),
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn local_const_function_and_class_branches() {
    let null_fn = resolve_one(
        r"package {
    public class T {
        public function run():void {
            const f:Function = null;
            f = null;
            f += 1;
        }
    }
}",
    );
    assert_eq!(
        errors(&null_fn)
            .into_iter()
            .filter(|(_, m)| m == &fn_assign("f"))
            .collect::<Vec<_>>(),
        vec![
            (4, fn_assign("f")),
            (5, fn_assign("f")),
            (6, fn_assign("f"))
        ],
        "{:?}",
        null_fn.diagnostics
    );

    let func_fn = resolve_one(
        r"package {
    public class T {
        public function run():void {
            const f:Function = function():void {};
            f = null;
            var g:Function = null;
            const h:Function = g;
            h = null;
        }
    }
}",
    );
    let relevant: Vec<(u32, String)> = errors(&func_fn)
        .into_iter()
        .filter(|(_, m)| m.contains("Illegal assignment"))
        .collect();
    assert_eq!(
        relevant,
        Vec::<(u32, String)>::new(),
        "{:?}",
        func_fn.diagnostics
    );

    let null_class = resolve_one(
        r"package {
    public class T {
        public function run():void {
            const c:Class = null;
            c = T;
        }
    }
}",
    );
    assert_eq!(
        errors(&null_class)
            .into_iter()
            .filter(|(_, m)| m == "Illegal assignment to class c.")
            .collect::<Vec<_>>(),
        vec![
            (4, "Illegal assignment to class c.".to_string()),
            (5, "Illegal assignment to class c.".to_string()),
        ],
        "{:?}",
        null_class.diagnostics
    );

    let holder_class = resolve_one(
        r"package {
    public class Holder {}
    public class T {
        public function run():void {
            const c:Class = Holder;
            c = null;
            const u = null;
            u = null;
        }
    }
}",
    );
    // Class-initialized `Class` const: silent. Untyped null const:
    // the plain const-var error at the store only.
    assert_eq!(
        errors(&holder_class)
            .into_iter()
            .filter(|(_, m)| m.contains("Illegal assignment"))
            .collect::<Vec<_>>(),
        vec![(
            8,
            "Illegal assignment to a variable specified as constant.".to_string()
        )],
        "{:?}",
        holder_class.diagnostics
    );
}

#[test]
fn cross_unit_method_store_errors_via_shared_tables() {
    let src_holder = r"
            package q {
                public class Holder {
                    public function meth():void {}
                }
            }
    ";
    let src_t = r"
            package r {
                import q.Holder;
                public class T {
                    public function run(h:Holder):void {
                        h.meth = null;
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
    let relevant: Vec<_> = joined
        .errors()
        .filter(|d| d.message == fn_assign("meth"))
        .collect();
    assert_eq!(
        relevant.len(),
        1,
        "errors: {:?}",
        joined.errors().collect::<Vec<_>>()
    );
}
