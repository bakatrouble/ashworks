//! `super.` stores and protected access through receiver static types
//! (`ConstantEvaluator.java:841-1018` SET branch, `:800-820` GET
//! branch, `:525-575` call branch).
//!
//! A `super` store walks the same trait chain as a load (watch40's
//! `Receiver::Super`): statics are invisible through the base
//! instance, consts/read-only slots report their own diagnostics,
//! and absent/private names report the slot-null witnesses. Protected
//! members are reachable only through a receiver typed as the
//! enclosing class or a subclass (`FlowAnalyzer.java:4680-4692`,
//! `:6451-6468`, `ObjectValue.java:338-339,438-444`) — a supertype-
//! typed receiver is inaccessible even inside a subclass.

use asc_frontend::parser::{parse, parse_handwritten};
use asc_frontend::semantics::{Resolution, Resolver};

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

fn undefined(name: &str, ty: &str) -> String {
    format!(
        "Access of possibly undefined property {name} through a reference with static type {ty}."
    )
}

fn inaccessible(name: &str, ty: &str) -> String {
    format!(
        "Attempted access of inaccessible property {name} through a reference with static type {ty}."
    )
}

fn inaccessible_method(name: &str, ty: &str) -> String {
    format!(
        "Attempted access of inaccessible method {name} through a reference with static type {ty}."
    )
}

const CONST: &str = "Illegal assignment to a variable specified as constant.";
const READ_ONLY: &str = "Property is read-only.";

#[test]
fn super_stores_share_the_load_slot_walk() {
    let resolution = resolve_one(
        r"
            package helpers {
                public class Base {
                    public var field:int;
                    public const K:int = 1;
                    public function get ro():String { return 'r'; }
                    private var priv:int;
                    protected var prot:int;
                    internal var intv:int;
                    public static var SV:int;
                    public static const SK:int = 2;
                    public static function get SRO():String { return 'r'; }
                }
                public class Sub extends Base {
                    public function run():void {
                        super.field = 1;
                        super.SK = 1;
                        super.SV = 1;
                        super.SRO = 'x';
                        super.K = 1;
                        super.ro = 'x';
                        super.priv = 1;
                        super.prot = 1;
                        super.intv = 1;
                        super.nosuch = 1;
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (17, undefined("SK", "helpers:Base")),
            (18, undefined("SV", "helpers:Base")),
            (19, undefined("SRO", "helpers:Base")),
            (20, CONST.to_string()),
            (21, READ_ONLY.to_string()),
            (22, inaccessible("priv", "helpers:Base")),
            (25, undefined("nosuch", "helpers:Base")),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn super_statics_stay_invisible_while_super_loads_and_nested_stores_are_clean() {
    let resolution = resolve_one(
        r"
            package helpers {
                public class Base {
                    public var field:int;
                    public var inner:Base;
                    public static const SK:int = 2;
                    protected var prot:int;
                }
                public class Sub extends Base {
                    public function ok():void {
                        super.field = 1;
                        super.prot = 1;
                        super.inner.field = 1;
                        var a:int = super.field;
                        var b:int = super.prot;
                        var c:int = super.SK;
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![(16, undefined("SK", "helpers:Base"))],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn compound_super_stores_accepted_and_diagnose_like_member_compounds() {
    // User direction 2026-12-16: compound assignment on a `super`
    // target is ALLOWED in the port (the reference grammar rejects
    // it — documented superset deviation). The store diagnoses
    // through the shared AssignMember walk exactly like a non-super
    // member compound target.
    let resolution = resolve_one(
        r"
            package helpers {
                public class Base {
                    public var field:int;
                    public const K:int = 1;
                    public function get ro():String { return 'r'; }
                    private var priv:int;
                    protected var prot:int;
                    public static const SK:int = 2;
                }
                public class Sub extends Base {
                    public function run():void {
                        super.field += 1;
                        super.prot += 1;
                        super.SK += 1;
                        super.K += 1;
                        super.ro += 'x';
                        super.priv += 1;
                        super.nosuch += 1;
                    }
                }
            }
        ",
    );
    // Slot-null compounds report load+store twice, like every
    // other member compound (watch42 general compound rule);
    // const/read-only slots stay once (their GET succeeds).
    assert_eq!(
        errors(&resolution),
        vec![
            (15, undefined("SK", "helpers:Base")),
            (15, undefined("SK", "helpers:Base")),
            (16, CONST.to_string()),
            (17, READ_ONLY.to_string()),
            (18, inaccessible("priv", "helpers:Base")),
            (18, inaccessible("priv", "helpers:Base")),
            (19, undefined("nosuch", "helpers:Base")),
            (19, undefined("nosuch", "helpers:Base")),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn super_compound_and_increment_parse_identically_in_both_parsers() {
    // Both parsers (Chumsky default + handwritten oracle) accept
    // compound assignment and increments on `super`-rooted targets
    // with identical ASTs (user ALLOW decision; the reference
    // grammar rejects the compound forms).
    let bodies = [
        "super.f += 1",
        "super.f -= 1",
        "super.f *= 1",
        "super.f /= 1",
        "super.f %= 1",
        "super.f &= 1",
        "super.f |= 1",
        "super.f ^= 1",
        "super.f <<= 1",
        "super.f >>= 1",
        "super.f >>>= 1",
        "super.f++",
        "super.f--",
        "++super.f",
        "--super.f",
        "super.f = 1",
        "this.f += 1",
        "super.inner.f += 1",
        "(super.f) += 1",
    ];
    for body in bodies {
        let src = format!(
            "package {{ public class Base {{ public var f:int; public var inner:Base; }} \
             public class Sub extends Base {{ public function g():void {{ {body}; }} }} }}"
        );
        assert_eq!(
            parse(&src),
            parse_handwritten(&src),
            "parser parity for `{body}`"
        );
    }
}

#[test]
fn protected_through_supertype_typed_receiver_is_inaccessible_from_subclass() {
    let resolution = resolve_one(
        r"
            package helpers {
                public class Base {
                    protected var prot:int;
                    protected function pm():void {}
                }
                public class Sub extends Base {
                    public function badLoad(h:Base):void {
                        var a:int = h.prot;
                        var b:int = h.prot;
                    }
                    public function badStore(h:Base):void { h.prot = 1; }
                    public function badCall(h:Base):void { h.pm(); }
                    public function okLoad(h:Sub):void {
                        var c:int = h.prot;
                        var d:int = this.prot;
                        var e:int = super.prot;
                        h.pm();
                    }
                    public static function staticBad(h:Base):void {
                        var f:int = h.prot;
                    }
                }
                public class Deep extends Sub {
                    public function bad(h:Sub):void {
                        var g:int = h.prot;
                    }
                    public function ok(h:Deep):void {
                        var i:int = h.prot;
                        var j:int = this.prot;
                        var k:int = super.prot;
                    }
                }
                public class Unrelated {
                    public function outside(h:Base):void {
                        var l:int = h.prot;
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (9, inaccessible("prot", "helpers:Base")),
            (10, inaccessible("prot", "helpers:Base")),
            (12, inaccessible("prot", "helpers:Base")),
            (13, inaccessible_method("pm", "helpers:Base")),
            (21, inaccessible("prot", "helpers:Base")),
            (26, inaccessible("prot", "helpers:Sub")),
            (36, inaccessible("prot", "helpers:Base")),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn protected_through_sibling_subclass_receiver_is_inaccessible() {
    let resolution = resolve_one(
        r"
            package helpers {
                public class Base {
                    protected var prot:int;
                    protected function pm():void {}
                    public var field:int;
                }
                public class Other extends Base {}
                public class Sub extends Base {
                    public function run(o:Other):void {
                        var a:int = o.prot;
                        o.pm();
                        var b:int = o.field;
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (11, inaccessible("prot", "helpers:Other")),
            (12, inaccessible_method("pm", "helpers:Other")),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn static_protected_keeps_class_form_behavior_under_the_receiver_gate() {
    let resolution = resolve_one(
        r"
            package helpers {
                public class Base {
                    protected static var SP:int = 5;
                    protected var prot:int;
                }
                public class Sub extends Base {
                    public function ok():void {
                        var a:int = Base.SP;
                        var b:int = this.prot;
                        var c:int = super.prot;
                    }
                    public function notInherited():void {
                        var d:int = Sub.SP;
                        var e:int = this.SP;
                        var f:int = super.SP;
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (14, undefined("SP", "Class")),
            (15, undefined("SP", "helpers:Sub")),
            (16, undefined("SP", "helpers:Base")),
        ],
        "{:?}",
        resolution.diagnostics
    );
}
