//! Assignment to const class members (`kError_AssignmentToConstVar`,
//! 1049): the SET slot is the const slot itself, diagnosed ahead
//! of the read-only branch (`ConstantEvaluator.java:969-971`).
//! Census facts: parsed classes record const data traits
//! (`member_details_of` in `inherit_provider.rs`); SWC classes
//! record `TraitKind::Const` traits (`abc_sig.rs` in
//! flex-compiler-core) — same `is_const` detail shape.

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{Resolution, Resolver};
use ash_asc_semantics::typed::SharedTables;

fn resolve_one(src: &str) -> Resolution {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.finish()
}

/// `(line, message)` for every error, sorted for stable compares.
fn errors(resolution: &Resolution) -> Vec<(u32, String)> {
    let mut out: Vec<(u32, String)> = resolution
        .errors()
        .map(|d| (d.span.line, d.message.clone()))
        .collect();
    out.sort();
    out
}

const CONST: &str = "Illegal assignment to a variable specified as constant.";
const READ_ONLY: &str = "Property is read-only.";

#[test]
fn const_member_stores_error_var_setter_getter_controls() {
    let resolution = resolve_one(
        r"
            package {
                public class Inner {
                    public const K:int = 3;
                    public static const SK:int = 4;
                    public var field:int;
                    public function get ro():String { return 'r'; }
                    private var _rw:String;
                    public function get rw():String { return _rw; }
                    public function set rw(v:String):void { _rw = v; }
                }
                public class Holder {
                    public const K:int = 1;
                    public static const SK:int = 2;
                    public var inner:Inner;
                }
                public class T {
                    public function run(h:Holder):void {
                        h.K = 5;
                        h.K += 5;
                        Holder.SK = 5;
                        h.inner.K = 5;
                        h.inner.field = 5;
                        h.inner.rw = 'x';
                        h.inner.ro = 'x';
                        Holder.K = 5;
                    }
                }
            }
        ",
    );
    // Instance/compound/static/nested const stores report the
    // const diagnostic; the var field and setter stay clean, the
    // getter-only segment keeps its read-only diagnostic, and an
    // instance const named through the class form finds no
    // static slot (possibly-undefined through Class).
    assert_eq!(
        errors(&resolution),
        vec![
            (19, CONST.to_string()),
            (20, CONST.to_string()),
            (21, CONST.to_string()),
            (22, CONST.to_string()),
            (25, READ_ONLY.to_string()),
            (
                26,
                "Access of possibly undefined property K through a reference with static type Class."
                    .to_string()
            ),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn inherited_this_and_bare_const_stores_error() {
    let resolution = resolve_one(
        r"
            package {
                public class Base {
                    public const K:int = 1;
                }
                public class Sub extends Base {
                    public function badThis():void { this.K = 5; }
                    public function badBare():void { K = 5; }
                    public function run(s:Sub):void { s.K = 5; }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (7, CONST.to_string()),
            (8, CONST.to_string()),
            (9, CONST.to_string()),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn cast_receivers_error_increments_stay_silent() {
    // Cast receivers type the final segment (const diagnostic);
    // increments record no store use — the reference compiles
    // `holder.K++` (the GET slot is a `VariableSlot`,
    // `ConstantEvaluator.java:1497`).
    let resolution = resolve_one(
        r"
            package {
                public class Inner {
                    public const K:int = 3;
                }
                public class Holder {
                    public var inner:Inner;
                    public const K:int = 1;
                }
                public class T {
                    public function run(h:Holder):void {
                        (h.inner as Inner).K = 5;
                        h.K++;
                        h.inner.K++;
                        h.K--;
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![(12, CONST.to_string())],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn class_typed_const_stays_silent_untyped_const_errors() {
    // `Class`-typed consts take Java's defined-class branch
    // (`ConstantEvaluator.java:935-945`), never the const-var
    // branch — reference-probed silent. An untyped const still
    // reports.
    let resolution = resolve_one(
        r"
            package {
                public class Holder {
                    public const CF:Class = Holder;
                    public const U = 5;
                }
                public class T {
                    public function run(h:Holder):void {
                        h.CF = null;
                        h.U = 5;
                    }
                }
            }
        ",
    );
    let relevant: Vec<(u32, String)> = errors(&resolution)
        .into_iter()
        .filter(|(_, message)| message.contains("constant") || message.contains("read-only"))
        .collect();
    assert_eq!(relevant, vec![(10, CONST.to_string())]);
}

#[test]
fn cross_unit_transitive_const_assignment_errors_via_shared_tables() {
    // `Inner` is reached only through `Holder`'s member type
    // (the assigning unit imports `Holder` alone); the merged
    // snapshot carries both units' traits.
    let src_inner = r"
            package p {
                public class Inner {
                    public const K:int = 3;
                }
            }
    ";
    let src_holder = r"
            package q {
                import p.Inner;
                public class Holder {
                    public var inner:Inner;
                }
            }
    ";
    let src_t = r"
            package r {
                import q.Holder;
                public class T {
                    public function run(h:Holder):void {
                        h.inner.K = 5;
                    }
                }
            }
    ";
    let mut shared = SharedTables::new();
    for src in [src_inner, src_holder] {
        let mut resolver = Resolver::new();
        resolver.add_source("sib.as", &parse(src).unwrap());
        shared.insert_resolution(&resolver.finish());
    }
    let mut rt = Resolver::new();
    rt.add_source("T.as", &parse(src_t).unwrap());
    let joined = rt.finish_with_catalog(Some(&shared), Some(&shared));
    let relevant: Vec<_> = joined.errors().filter(|d| d.message == CONST).collect();
    assert_eq!(
        relevant.len(),
        1,
        "errors: {:?}",
        joined.errors().collect::<Vec<_>>()
    );
}
