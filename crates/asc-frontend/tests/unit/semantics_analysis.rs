//! Analysis-fidelity ports for `FlowAnalyzer` / `ConstantEvaluator` gaps:
//!
//! * member-reference prototype base for flow narrowing
//!   (`ConstantEvaluator.evaluate(MemberExpressionNode)`,
//!   `ConstantEvaluator.java:1196-1240`);
//! * analysis-side namespace-qualifier resolution
//!   (`FlowAnalyzer.evaluate(QualifiedIdentifierNode)`,
//!   `FlowAnalyzer.java:225-370`).

use asc_frontend::parser::parse;
use asc_frontend::semantics::{Resolution, Resolver};

fn resolve_one(src: &str) -> Resolution {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.finish()
}

// ---------- item 4: member-expression prototype base ----------

#[test]
fn this_field_read_narrows_untyped_local_to_field_type() {
    // `var v = this.field;` where `field:Widget` — the reference attaches
    // `Widget`'s prototype to the member reference, so the flow type of
    // `v` is `Widget` and a missing method is a strict error.
    let resolution = resolve_one(
        r"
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
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert!(
        errors[0].message.contains("static type Widget"),
        "{}",
        errors[0].message
    );
}

#[test]
fn typed_local_field_read_narrows_untyped_local() {
    // `var w:Widget = …; var v = w.field;` narrows `v` to the declared
    // type of `Widget.field`, not to `*`.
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
                    var w:Widget = new Widget();
                    var v = w.field;
                    v.missing();
                }
            }
        }
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert!(
        errors[0].message.contains("static type Inner"),
        "{}",
        errors[0].message
    );
}

#[test]
fn new_receiver_field_read_narrows_untyped_local() {
    // `var v = new Widget().field;` — the member base is a `new` target
    // with a known class, so the field type narrows `v` too.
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
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert!(
        errors[0].message.contains("static type Inner"),
        "{}",
        errors[0].message
    );
}

#[test]
fn conditional_with_matching_branches_narrows() {
    // Both branches narrow to `Widget`: the reference keeps the joined
    // prototype base instead of forcing the coerce-to-Object path.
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
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert!(
        errors[0].message.contains("static type Widget"),
        "{}",
        errors[0].message
    );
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

// ---------- item 2: computeNamespaces selection ----------

#[test]
fn compute_namespaces_selects_access_ids_in_reference_priority() {
    let resolver = Resolver::new();
    let ctx = asc_frontend::semantics::namespaces::NsContext {
        in_class: true,
        in_package: true,
    };
    let attr = |s: &str| s.to_string();
    let sel = resolver.compute_namespaces(&[attr("public"), attr("private")], ctx);
    assert_eq!(sel.ids, ["private"]); // private wins over public
    let sel = resolver.compute_namespaces(&[attr("protected")], ctx);
    assert_eq!(sel.ids, ["protected"]);
    let sel = resolver.compute_namespaces(&[attr("public")], ctx);
    assert_eq!(sel.ids, ["public"]);
    let sel = resolver.compute_namespaces(&[attr("internal")], ctx);
    assert_eq!(sel.ids, ["internal"]);
    let sel = resolver.compute_namespaces(&[], ctx);
    assert_eq!(sel.ids, ["internal"]); // default namespace
    let sel = resolver.compute_namespaces(&[attr("myNs")], ctx);
    assert_eq!(sel.ids, ["myNs"]); // user namespace
}

#[test]
fn compute_namespaces_internal_outside_package_uses_public_fallback() {
    // Java `FlowAnalyzer.java:3148-3155`: `internal` with an empty
    // `public_namespaces` stack falls back to the public namespace id.
    let resolver = Resolver::new();
    let ctx = asc_frontend::semantics::namespaces::NsContext::default();
    let sel = resolver.compute_namespaces(&["internal".to_string()], ctx);
    assert_eq!(sel.ids, ["public"]);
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
