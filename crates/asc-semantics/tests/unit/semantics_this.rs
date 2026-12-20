//! Resolver explicit-`this` member-access tests: strict property
//! checks on known static types, dynamic-class silence, and nested
//! closure scope-set resolution.

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{Resolution, Resolver};

fn resolve_one(src: &str) -> Resolution {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.finish()
}

#[test]
fn this_member_read_and_write_of_missing_member_error_through_static_type() {
    // Strict property access on a known receiver: reads and writes of
    // a member absent from the (baseless) class report
    // `Access of possibly undefined property … through a reference
    // with static type …`, pointing at the name after the dot.
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    public function run():void {
                        this.nope = 1;
                    }
                    public function get():Object { return this.nope; }
                }
            }
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 2, "errors: {errors:?}");
    for error in &errors {
        assert!(
            error.message.starts_with(
                "Access of possibly undefined property nope through a reference with static type T."
            ),
            "{}",
            error.message
        );
    }
    assert_eq!((errors[0].span.line, errors[0].span.column), (5, 30));
    assert_eq!((errors[1].span.line, errors[1].span.column), (7, 64));
}

#[test]
fn dynamic_class_accepts_unknown_this_members() {
    // `dynamic public class …`: reads, writes, and calls of unknown
    // `this.` members are silently accepted by the reference.
    let resolution = resolve_one(
        r"
            package {
                dynamic public class T {
                    public function run():void {
                        this.nope = 1;
                        this.nope();
                    }
                    public function get():Object { return this.nope; }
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
fn nested_closure_this_access_stays_silent() {
    // Inside a nested function the reference resolves `this` through
    // the scope set, so unknown member reads and calls stay silent.
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    public function run():void {
                        var g:Function = function():void {
                            this.nope = 1;
                            this.nope();
                            var x:Object = this.nope;
                        };
                        g();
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
fn known_this_members_stay_silent() {
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    public var x:int = 1;
                    public function g():int { return x; }
                    public function run():int {
                        this.x = 2;
                        return this.x + this.g();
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
    assert!(
        resolution.warnings().next().is_none(),
        "warnings: {:?}",
        resolution.warnings().collect::<Vec<_>>()
    );
}

#[test]
fn this_compound_unknown_member_reports_twice() {
    // `this.nope += 1` is a load plus a store in the reference: the
    // strict property error fires for both halves, at the same span.
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    public function run():void {
                        this.nope += 1;
                    }
                }
            }
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 2, "errors: {errors:?}");
    for error in &errors {
        assert!(
            error.message.starts_with(
                "Access of possibly undefined property nope through a reference with static type T."
            ),
            "{}",
            error.message
        );
    }
    assert_eq!(errors[0].span, errors[1].span);
}

#[test]
fn this_setter_only_plain_store_stays_silent() {
    // `this.mxmlContent = …` over a setter-only trait (spark Group):
    // a plain `=` store records no load, so the missing GET slot
    // stays silent; reads and compound stores still evaluate the
    // GET side (`ConstantEvaluator.java:800-820`).
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    private var _content:Array;
                    public function set content(v:Array):void { _content = v; }
                    public function run():void {
                        this.content = [];
                    }
                    public function read():Object { return this.content; }
                    public function bump():void { this.content += []; }
                }
            }
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    // The read and the compound load pair (the port records the
    // compound `this.` load twice, like the unknown-member case);
    // the plain store contributes none.
    assert_eq!(errors.len(), 3, "errors: {errors:?}");
    for error in &errors {
        assert!(
            error
                .message
                .starts_with("Access of possibly undefined property content"),
            "{}",
            error.message
        );
    }
    assert_eq!(errors[1].span, errors[2].span);
}
