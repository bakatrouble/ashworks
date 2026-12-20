//! Analysis-fidelity ports for `FlowAnalyzer` / `ConstantEvaluator` gaps:
//!
//! * member-reference prototype base for flow narrowing
//!   (`ConstantEvaluator.evaluate(MemberExpressionNode)`,
//!   `ConstantEvaluator.java:1196-1240`);
//! * analysis-side namespace-qualifier resolution
//!   (`FlowAnalyzer.evaluate(QualifiedIdentifierNode)`,
//!   `FlowAnalyzer.java:225-370`).

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{Resolution, Resolver};

fn resolve_one(src: &str) -> Resolution {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.finish()
}

// ---------- item 4: member-expression prototype base ----------

#[test]
fn field_read_untyped_local_stays_dynamic_for_members() {
    // Both field-read shapes leave the local untyped to the slot
    // lookup (`*`), so a missing method on it is silent in the
    // reference: `var v = this.field;` (reference-probed), and
    // `var w:Widget = …; var v = w.field;` through a typed local.
    let this_field = r"
        package {
            public class Widget {
                public function paint():void {}
            }
            public class T {
                private var field:Widget;
                public function run():void {
                    var v = this.field;
                    v.missing();
                }
            }
        }
        ";
    let typed_local_field = r"
        package {
            public class Inner {
                public function ping():void {}
            }
            public class Widget {
                public var field:Inner;
            }
            public class T {
                public function run():void {
                    var w:Widget = new Widget();
                    var v = w.field;
                    v.missing();
                }
            }
        }
        ";
    for (label, src) in [
        ("this.field", this_field),
        ("typed local w.field", typed_local_field),
    ] {
        let resolution = resolve_one(src);
        let errors: Vec<_> = resolution.errors().collect();
        assert!(errors.is_empty(), "{label} errors: {errors:?}");
    }
}

#[test]
fn new_receiver_field_read_untyped_local_stays_dynamic_for_members() {
    // `var v = new Widget().field;` leaves `v` untyped for the slot
    // lookup (`*`), so a missing method is silent.
    let resolution = resolve_one(
        r"
        package {
            public class Inner {
                public function ping():void {}
            }
            public class Widget {
                public var field:Inner;
            }
            public class T {
                public function run():void {
                    var v = new Widget().field;
                    v.missing();
                }
            }
        }
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    assert!(errors.is_empty(), "errors: {errors:?}");
}

#[test]
fn conditional_with_matching_branches_stays_dynamic_for_members() {
    // Both branches have the same type, but `var v` is still untyped
    // to the slot lookup, so a missing method is silent.
    let resolution = resolve_one(
        r"
        package {
            public class Widget {
                public function paint():void {}
            }
            public class T {
                public function run(b:Boolean):void {
                    var a:Widget = new Widget();
                    var v = b ? a : a;
                    v.missing();
                }
            }
        }
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    assert!(errors.is_empty(), "errors: {errors:?}");
}

#[test]
fn conditional_with_mismatched_branches_stays_dynamic() {
    // Differing branch types force the coerce-to-Object path
    // (`ConstantEvaluator.java:1198-1204`): the result is dynamic and a
    // missing member stays silent. Guards against over-narrowing.
    let resolution = resolve_one(
        r"
        package {
            public class Widget {}
            public class T {
                public function run(b:Boolean):void {
                    var a:Widget = new Widget();
                    var s:String = 'x';
                    var v = b ? a : s;
                    v.missing();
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

// ---------- item 3: analysis-side namespace qualifier ----------

#[test]
fn unresolved_namespace_qualifier_stays_silent() {
    // `noSuchNs::foo`: the reference's `evaluate(QualifiedIdentifierNode)`
    // builds no reference value when the qualifier resolves nowhere and
    // returns silently (`FlowAnalyzer.java:328-336`). The `Undefined
    // namespace.` arm (`:341`) is for a qualifier that is neither a member
    // expression nor a string literal — a shape this grammar never makes
    // an identifier qualifier. Regression guard for the generated
    // `mx_internal::equals` accesses (SDK namespace, off-catalog).
    let resolution = resolve_one(
        r"
        package {
            public class T {
                public function run():void {
                    var x:* = noSuchNs::foo;
                }
            }
        }
        ",
    );
    assert!(
        resolution.diagnostics.is_empty(),
        "diagnostics: {:?}",
        resolution.diagnostics
    );
}

#[test]
fn defined_namespace_qualifier_is_silent() {
    // A namespace defined in another unit of the same compilation is
    // resolved through the package namespace table — no diagnostic.
    let program = parse("package { public namespace nsA; }").expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("nsA.as", &program);
    let program = parse(
        r"
        package {
            public class T {
                public function run():void {
                    var x:* = nsA::foo;
                }
            }
        }
        ",
    )
    .expect("fixture parses");
    resolver.add_source("T.as", &program);
    let resolution = resolver.finish();
    assert!(
        resolution.errors().next().is_none(),
        "errors: {:?}",
        resolution.errors().collect::<Vec<_>>()
    );
}
