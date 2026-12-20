//! Semantics: ConstantEvaluator-style coercion diagnostics
//! (binary/assignment/return operands, member-literal defaults,
//! Boolean-target Lint warning) and member-initializer double
//! evaluation — reference shapes from
//! `ConstantEvaluator.java:1560-1882` + `:2627-2655` + `:3611`,
//! `Context.java:765-789`. Split from `semantics_inherit` for the
//! 400-line layout.

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{Resolution, Resolver, Severity};

fn resolve_files(files: &[(&str, &str)]) -> Resolution {
    let mut resolver = Resolver::new();
    resolver.set_strict(true);
    for (path, src) in files {
        let program = parse(src).expect("fixture parses");
        resolver.add_source(path, &program);
    }
    resolver.finish()
}

fn errors(resolution: &Resolution) -> Vec<(String, u32, u32)> {
    resolution
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            (
                d.message
                    .split(" [at ")
                    .next()
                    .unwrap_or(&d.message)
                    .to_string(),
                d.span.line,
                d.span.column,
            )
        })
        .collect()
}

fn warnings(resolution: &Resolution) -> Vec<String> {
    resolution
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Warning)
        .map(|d| d.message.clone())
        .collect()
}

#[test]
fn member_initializer_diagnostics_duplicate_local_ones_do_not() {
    let resolution = resolve_files(&[(
        "Test.as",
        "package {\npublic class Test {\npublic var m = nosuchvar1;\npublic function f():void { var l = nosuchvar2; }\n}\n}\n",
    )]);
    let errs = errors(&resolution);
    // The member initializer's second evaluation lands with its own
    // statement, before the function body evaluates
    // (`ConstantEvaluator.java:3591` statements, `:3611`
    // instance-initializer loop, `:3646` function expressions); the
    // local initializer evaluates once.
    assert_eq!(
        errs.iter().map(|(m, _, _)| m.as_str()).collect::<Vec<_>>(),
        vec![
            "Access of undefined property nosuchvar1.",
            "Access of undefined property nosuchvar1.",
            "Access of undefined property nosuchvar2.",
        ],
        "{errs:?}"
    );
}

#[test]
fn member_initializer_duplication_groups_by_var_statement() {
    // One comma-list statement repeats as a block; two same-line
    // statements repeat per statement (the MXML log adapter then
    // collapses each statement's repeat:
    // `AbstractSyntaxTreeLogAdapter.java:88-119`).
    let resolution = resolve_files(&[(
        "Test.as",
        "package {\npublic class Test {\npublic var a = u1, b = u2; public var c = u3; public var d = u4;\n}\n}\n",
    )]);
    let errs = errors(&resolution);
    assert_eq!(
        errs.iter().map(|(m, _, _)| m.as_str()).collect::<Vec<_>>(),
        vec![
            "Access of undefined property u1.",
            "Access of undefined property u2.",
            "Access of undefined property u1.",
            "Access of undefined property u2.",
            "Access of undefined property u3.",
            "Access of undefined property u3.",
            "Access of undefined property u4.",
            "Access of undefined property u4.",
        ],
        "{errs:?}"
    );
}

#[test]
fn binary_operand_coercions_match_constant_evaluator() {
    // Literal operands both diagnose; a folded comparison operand
    // types as `*` and does not (`ConstantEvaluator.java:2098`).
    let resolution = resolve_files(&[(
        "Test.as",
        "package {\npublic class Test {\npublic function f():void {\nvar a = true & false;\nvar b = true & false < true;\nvar c = true & (false < true);\nvar d = \"x\" * 1;\n}\n}\n}\n",
    )]);
    let errs = errors(&resolution);
    assert_eq!(errs.len(), 5, "{errs:?}");
    assert!(
        errs.iter().all(|(m, _, _)| m.starts_with(
            "Implicit coercion of a value of type Boolean to an unrelated type Number."
        ) || m.starts_with(
            "Implicit coercion of a value of type String to an unrelated type Number."
        )),
        "{errs:?}"
    );
}

#[test]
fn typed_member_literal_reports_incompatible_default_then_coercion() {
    let resolution = resolve_files(&[(
        "Test.as",
        "package {\npublic class Test {\npublic var s:Number = true;\npublic function f():void { var l:Number = true; }\n}\n}\n",
    )]);
    let errs = errors(&resolution);
    assert_eq!(
        errs.iter().map(|(m, _, _)| m.as_str()).collect::<Vec<_>>(),
        vec![
            "Incompatible default value of type Boolean where Number is expected.",
            "Implicit coercion of a value of type Boolean to an unrelated type Number.",
            "Implicit coercion of a value of type Boolean to an unrelated type Number.",
        ],
        "{errs:?}"
    );
}

#[test]
fn boolean_target_literal_warns_instead_of_erroring() {
    let resolution = resolve_files(&[(
        "Test.as",
        "package {\npublic class Test {\npublic function f():void { var s:Boolean = \"x\"; }\n}\n}\n",
    )]);
    assert!(
        errors(&resolution).is_empty(),
        "{:?}",
        resolution.diagnostics
    );
    assert!(
        warnings(&resolution).iter().any(|w| w
            == "String used where a Boolean value was expected.  The expression will be type coerced to Boolean."),
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn assignment_and_return_coercions() {
    let resolution = resolve_files(&[(
        "Test.as",
        "package {\npublic class Test {\npublic var n:Number;\npublic function f():void { n = true; }\npublic function g():Number { return \"x\"; }\n}\n}\n",
    )]);
    let errs = errors(&resolution);
    assert_eq!(errs.len(), 2, "{errs:?}");
    assert!(
        errs[0].0.starts_with(
            "Implicit coercion of a value of type Boolean to an unrelated type Number."
        )
    );
    assert!(
        errs[1].0.starts_with(
            "Implicit coercion of a value of type String to an unrelated type Number."
        )
    );
}

#[test]
fn object_operand_takes_subtype_message() {
    let resolution = resolve_files(&[(
        "Test.as",
        "package {\npublic class Test {\npublic function f():void { var o:Object; var s = o & true; }\n}\n}\n",
    )]);
    let errs = errors(&resolution);
    assert_eq!(errs.len(), 2, "{errs:?}");
    assert_eq!(
        errs[0].0,
        "Implicit coercion of a value with static type Object to a possibly unrelated type Number."
    );
}
