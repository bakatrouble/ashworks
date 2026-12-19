//! Reference-shaped declaration/assignment/accessor diagnostics
//! (duplicate definitions, const assignment, assignment in conditionals,
//! accessor type agreement, unknown namespaces).

use asc_parser::parser::parse;
use asc_semantics::semantics::{Resolution, Resolver};

fn resolve_one(src: &str) -> Resolution {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.set_strict(true);
    resolver.add_source("test.as", &program);
    resolver.finish()
}

fn messages(resolution: &Resolution) -> Vec<(String, u32, u32)> {
    resolution
        .diagnostics
        .iter()
        .map(|d| (d.message.clone(), d.span.line, d.span.column))
        .collect()
}

#[test]
fn duplicate_variable_warns_at_repeated_name() {
    // The `as3-i-dup-var-00` shape: `var d` twice in one activation.
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    public function T() {
                        var d:int = 1;
                        var d:int = 2;
                    }
                }
            }
        ",
    );
    let all = messages(&resolution);
    assert_eq!(
        all,
        vec![("Duplicate variable definition.".to_string(), 6, 29)],
        "{all:?}"
    );
}

#[test]
fn duplicate_param_warns_at_repeated_name() {
    // The `as3-x-dup-param-00` shape.
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    public function T() {
                        function dup200(a:int, a:int):int { return a; }
                    }
                }
            }
        ",
    );
    let all = messages(&resolution);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(
        all[0].0,
        "More than one argument named 'a' specified.  References to that argument will always resolve to the last one."
    );
    assert_eq!((all[0].1, all[0].2), (5, 48));
}

#[test]
fn duplicate_method_errors_at_repeated_name() {
    // The `as3-i-dup-method-00` shape: two `m()` in one class.
    let mut resolver = Resolver::new();
    resolver.add_source(
        "Dup100.as",
        &parse(
            r"
            package {
                public class Dup100 {
                    public function m():void {}
                    public function m():void {}
                }
            }
        ",
        )
        .unwrap(),
    );
    let resolution = resolver.finish();
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert_eq!(errors[0].message, "Duplicate function definition.");
    assert_eq!((errors[0].span.line, errors[0].span.column), (5, 37));
}

#[test]
fn getter_setter_pair_without_conflict_stays_silent() {
    // A get/set pair shares the property name without duplicating.
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    private var _v:int;
                    public function get v():int { return _v; }
                    public function set v(x:int):void { _v = x; }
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
fn accessor_type_mismatch_errors_at_both_types() {
    // The `as3-z-getsetmm-00` shape: getter `:int`, setter `x:String`.
    let mut resolver = Resolver::new();
    resolver.add_source(
        "GS300.as",
        &parse(
            r"
            package {
                public class GS300 {
                    private var _v:int;
                    public function get v():int { return _v; }
                    public function set v(x:String):void { _v = 0; }
                }
            }
        ",
        )
        .unwrap(),
    );
    let resolution = resolver.finish();
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 2, "errors: {errors:?}");
    for error in &errors {
        assert_eq!(error.message, "Accessor types must match.");
    }
    let mut positions: Vec<(u32, u32)> = errors
        .iter()
        .map(|d| (d.span.line, d.span.column))
        .collect();
    positions.sort_unstable();
    assert_eq!(positions, vec![(5, 45), (6, 45)]);
}

#[test]
fn accessor_mismatch_diagnostics_are_name_sorted() {
    // FLEX-327 determinism: the getter/setter agreement check
    // iterates a HashMap internally; diagnostics must come out in
    // accessor-name order (`alpha` before `zeta`, source order is
    // the reverse), getter site before setter site per pair.
    let resolution = resolve_one(
        r"
            package {
                public class Pairs {
                    private var _v:int;
                    public function get zeta():int { return _v; }
                    public function set zeta(x:String):void { _v = 0; }
                    public function get alpha():String { return null; }
                    public function set alpha(x:int):void { _v = x; }
                }
            }
        ",
    );
    let accessor: Vec<_> = messages(&resolution)
        .into_iter()
        .filter(|(message, _, _)| message == "Accessor types must match.")
        .collect();
    assert_eq!(
        accessor,
        vec![
            ("Accessor types must match.".to_string(), 7, 49),
            ("Accessor types must match.".to_string(), 8, 49),
            ("Accessor types must match.".to_string(), 5, 48),
            ("Accessor types must match.".to_string(), 6, 48),
        ],
        "accessor diagnostics in name order: {accessor:?}"
    );
}

#[test]
fn const_reassignment_errors_at_value() {
    // The `as3-i-const-assign-00` shape: `K = 2` where `K` is const.
    // The reference caret sits at the assigned value, not the target.
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    public function T() {
                        const K:int = 1;
                        K = 2;
                    }
                }
            }
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert_eq!(
        errors[0].message,
        "Illegal assignment to a variable specified as constant."
    );
    assert_eq!((errors[0].span.line, errors[0].span.column), (6, 29));
}

#[test]
fn untyped_variable_warns_no_type_declaration() {
    // `mu-lint-gym` shape: `var v = …` (no annotation) is a lint warning
    // at the variable name; `var v:*` stays quiet.
    let resolution = resolve_one(
        "package {\npublic class T {\npublic function T() {\nvar v = 1;\nvar w:* = 2;\n}\n}\n}\n",
    );
    let all = messages(&resolution);
    assert_eq!(
        all,
        vec![("variable 'v' has no type declaration.".to_string(), 4, 5)],
        "{all:?}"
    );
}

#[test]
fn assignment_in_condition_warns_at_assignment() {
    // The `as3-w-lintshapes-00` shape: `if (x = 1)`.
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    public function T() {
                        var x:int = 0;
                        if (x = 1) {
                        }
                    }
                }
            }
        ",
    );
    let all = messages(&resolution);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(
        all[0].0,
        "Assignment within conditional.  Did you mean == instead of =?"
    );
    assert_eq!((all[0].1, all[0].2), (6, 29));
}

#[test]
fn unknown_namespace_directive_errors() {
    // The `as3-i-bad-use-ns-00` shape: `use namespace noSuchNs`.
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    public function T() {
                        use namespace noSuchNs;
                    }
                }
            }
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert_eq!(
        errors[0].message,
        "Namespace was not found or is not a compile-time constant."
    );
    assert_eq!((errors[0].span.line, errors[0].span.column), (5, 39));
}

#[test]
fn assignment_to_non_reference_errors() {
    // The `mu-lx-ushr-assign-00` shape: `8 >>>= 1`.
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    public function T() {
                        var v:int = 8 >>>= 1;
                    }
                }
            }
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert_eq!(errors[0].message, "Cannot assign to a non-reference value.");
    assert_eq!((errors[0].span.line, errors[0].span.column), (5, 37));
}

#[test]
fn return_value_in_void_function_errors_at_value_end() {
    // The `as3-z-retvoid-00` shape: `return 1;` in `:void` reports at the
    // end of the value (the reference caret is on the `;`).
    let resolution = resolve_one(
        "package {\npublic class RetV300 {\npublic static function go():void { return 1; }\n}\n}\n",
    );
    let all = messages(&resolution);
    assert_eq!(
        all,
        vec![(
            "Return value must be undefined. [at 3:44]".to_string(),
            3,
            44
        )],
        "{all:?}"
    );
}

#[test]
fn missing_return_value_errors_at_closing_brace() {
    // The `as3-z-noreturn-00` shape: no `return <value>` in an `:int`
    // function reports at the closing `}`.
    let resolution = resolve_one(
        "package {\npublic class NoRet300 {\npublic static function noRet300():int { var x:int = 1; }\n}\n}\n",
    );
    let all = messages(&resolution);
    assert_eq!(
        all,
        vec![(
            "Function does not return a value. [at 3:56]".to_string(),
            3,
            56
        )],
        "{all:?}"
    );
}

#[test]
fn unrelated_literal_init_errors_at_value() {
    // The `as3-i-type-mismatch-00` shape: `var i:int = "nope100";`.
    let resolution = resolve_one(
        "package {\npublic class T {\npublic function T() {\nvar i:int = \"nope100\";\n}\n}\n}\n",
    );
    let all = messages(&resolution);
    assert_eq!(
        all,
        vec![(
            "Implicit coercion of a value of type String to an unrelated type int. [at 4:13]"
                .to_string(),
            4,
            13
        )],
        "{all:?}"
    );
}

#[test]
fn duplicate_class_errors_at_repeated_name() {
    // The `mu-as-line-swap` shape: a class repeating a function name in
    // the same scope.
    let resolution = resolve_one(
        "package {\npublic function MuAsLineSwap() {}\npublic class MuAsLineSwap {\n}\n}\n",
    );
    let all = messages(&resolution);
    assert_eq!(
        all,
        vec![
            (
                "return value for function 'MuAsLineSwap' has no type declaration.".to_string(),
                2,
                30
            ),
            (
                "Duplicate class definition: MuAsLineSwap. [at 3:14]".to_string(),
                3,
                14
            ),
        ],
        "{all:?}"
    );
}
