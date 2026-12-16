//! Resolver call-check tests (was `semantics.rs` unit tests, part 2).

use asc_frontend::parser::parse;
use asc_frontend::semantics::{Resolution, Resolver};
use asc_frontend::typed::SharedTables;

fn resolve_one(src: &str) -> Resolution {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.set_strict(true);
    resolver.add_source("test.as", &program);
    resolver.finish()
}

/// Non-strict resolution (`-strict=false`): undefined-method errors
/// stay silent (dynamic lookup).
fn resolve_one_open(src: &str) -> Resolution {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.finish()
}

#[test]
fn with_body_calls_stay_silent() {
    // Java skips the strict check at `withDepth != -1`.
    let resolution = resolve_one(
        r"
            function f(o:Object):void {
                with (o) {
                    whatever(1);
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
fn known_type_receiver_checks_members() {
    // Flow typing makes `w.paint()` a static call whether the typed
    // receiver comes from a field declaration or a parameter. Both
    // forms pin the same "undefined method through static receiver"
    // diagnostic, so they share one parameterized test.
    for (receiver, src) in [
        (
            "var field",
            r"
            package {
                public class Widget {
                    public function paint():void {}
                }
                public class T {
                    private var w:Widget;
                    public function run():void {
                        w.paint();
                        w.missing();
                    }
                }
            }
        ",
        ),
        (
            "parameter",
            r"
            package {
                public class Widget {
                    public function paint():void {}
                }
                public class T {
                    public function run(w:Widget):void {
                        w.paint();
                        w.missing();
                    }
                }
            }
        ",
        ),
    ] {
        let resolution = resolve_one(src);
        let errors: Vec<_> = resolution.errors().collect();
        assert_eq!(errors.len(), 1, "{receiver} errors: {errors:?}");
        assert!(
            errors[0].message.starts_with(
                "Call to a possibly undefined method missing through a reference with static type Widget."
            ),
            "{receiver}: {}",
            errors[0].message
        );
    }
}

#[test]
fn inferred_new_type_narrows_receiver() {
    // `var w = new Widget();` narrows the absent annotation to `Widget`.
    let friendly = resolve_one(
        r"
            package {
                public class Widget {
                    public function paint():void {}
                }
                public class T {
                    public function run():void {
                        var w = new Widget();
                        w.paint();
                    }
                }
            }
        ",
    );
    assert!(
        friendly.errors().next().is_none(),
        "errors: {:?}",
        friendly.errors().collect::<Vec<_>>()
    );
    let broken = resolve_one(
        r"
            package {
                public class Widget {
                    public function paint():void {}
                }
                public class T {
                    public function run():void {
                        var w = new Widget();
                        w.missing();
                    }
                }
            }
        ",
    );
    let errors: Vec<_> = broken.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert!(
        errors[0].message.contains("static type Widget"),
        "{}",
        errors[0].message
    );
}

#[test]
fn inherited_members_resolve_through_local_base() {
    // A fully-known local base chain is checked, not assumed: present
    // members stay silent, absent ones error.
    let silent = resolve_one(
        r"
            package {
                public class Base {
                    public function inherited():void {}
                }
                public class Child extends Base {
                    public function run():void {
                        this.inherited();
                    }
                }
            }
        ",
    );
    assert!(
        silent.errors().next().is_none(),
        "errors: {:?}",
        silent.errors().collect::<Vec<_>>()
    );
    let noisy = resolve_one(
        r"
            package {
                public class Base {
                    public function inherited():void {}
                }
                public class Child extends Base {
                    public function run():void {
                        this.missing();
                    }
                }
            }
        ",
    );
    let errors: Vec<_> = noisy.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert!(
        errors[0].message.contains("static type Child"),
        "{}",
        errors[0].message
    );
}

#[test]
fn class_receiver_checks_static_chain() {
    // `Widget.paint()` on a same-file class: present is silent …
    let silent = resolve_one(
        r"
            package {
                public class Widget {
                    public static function create():void {}
                }
                public class T {
                    public function run():void {
                        Widget.create();
                    }
                }
            }
        ",
    );
    assert!(
        silent.errors().next().is_none(),
        "errors: {:?}",
        silent.errors().collect::<Vec<_>>()
    );
    // … and absent errors through the class as the static type.
    let noisy = resolve_one(
        r"
            package {
                public class Widget {
                    public static function create():void {}
                }
                public class T {
                    public function run():void {
                        Widget.missing();
                    }
                }
            }
        ",
    );
    let errors: Vec<_> = noisy.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert!(
        errors[0].message.contains("static type Widget"),
        "{}",
        errors[0].message
    );
}

#[test]
fn cross_unit_tables_resolve_staged_siblings() {
    // Unit A defines `p.Widget`; unit B calls it without any local
    // definition. Per-unit isolation warns on B; the shared tables
    // (the trait boundary) resolve it.
    let src_a = "package p { public class Widget { public function paint():void {} } }";
    let src_b = r"
            package q {
                import p.Widget;
                public class T {
                    public function run(w:Widget):void {
                        w.paint();
                    }
                }
            }
    ";
    let mut alone = Resolver::new();
    alone.add_source("B.as", &parse(src_b).unwrap());
    let isolated = alone.finish();
    assert!(
        isolated.warnings().next().is_some() || isolated.errors().next().is_some(),
        "per-unit isolation should not resolve the staged sibling"
    );
    let mut ra = Resolver::new();
    ra.add_source("A.as", &parse(src_a).unwrap());
    let shared = {
        let mut tables = SharedTables::new();
        tables.insert_resolution(&ra.finish());
        tables
    };
    let mut rb = Resolver::new();
    rb.add_source("B.as", &parse(src_b).unwrap());
    let joined = rb.finish_with_catalog(Some(&shared), Some(&shared));
    assert!(
        joined.errors().next().is_none(),
        "errors: {:?}",
        joined.errors().collect::<Vec<_>>()
    );
    assert!(
        joined.warnings().next().is_none(),
        "warnings: {:?}",
        joined.warnings().collect::<Vec<_>>()
    );
}

#[test]
fn upper_camel_bare_call_to_broken_import_errors() {
    // The binding proves the name is not a type (its import failed),
    // so even UpperCamel errors like any other call.
    let resolution = resolve_one(
        r"
            package {
                import no.such.Widget;
                public class T {
                    public function run():void {
                        var t:Object = Widget(x);
                    }
                }
            }
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    assert!(
        errors
            .iter()
            .any(|d| d.message.contains("possibly undefined method Widget.")),
        "errors: {errors:?}"
    );
}

#[test]
fn new_call_checks_callee_like_bare_call() {
    // `new Missing()` (lowercase, unresolvable) errors like a bare call;
    // `new Widget()` (resolving) and `new SomeVO()` (UpperCamel, unbound
    // — a possible off-path type) stay non-errors.
    let noisy = resolve_one(
        r"
            package {
                public class T {
                    public function run():void {
                        var t:Object = new missing();
                    }
                }
            }
        ",
    );
    let error_texts: Vec<String> = noisy.errors().map(|d| d.message.clone()).collect();
    assert!(
        error_texts
            .iter()
            .any(|m| m.contains("possibly undefined method missing.")),
        "errors: {error_texts:?}"
    );
    let silent = resolve_one_open(
        r"
            package {
                public class Widget {}
                public class T {
                    public function run():void {
                        var a:Object = new Widget();
                        var x:int = 0;
                        var b:Object = new SomeVO(x);
                    }
                }
            }
        ",
    );
    assert!(
        silent.errors().next().is_none(),
        "errors: {:?}",
        silent.errors().collect::<Vec<_>>()
    );
}
