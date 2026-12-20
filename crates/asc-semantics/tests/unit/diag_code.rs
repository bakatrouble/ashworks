//! Structured diagnostic codes: classification must follow the code stamped
//! at the emission site, never the rendered message text.
//!
//! Java rules: `WarningConstants.java:559/475/85/487` (lint warning codes),
//! `ErrorConstants.java:76/91-92` (recovery codes).

use ash_asc_parser::diag::AscCode;
use ash_asc_parser::lexer::Span;
use ash_asc_parser::parser::{parse, parse_all_with_defines};
use ash_asc_semantics::semantics::Resolver;
use ash_asc_semantics::semantics::symbols::{Diagnostic, Severity};

fn synthetic(message: &str, code: AscCode) -> Diagnostic {
    Diagnostic {
        path: "Synthetic.as".to_string(),
        message: message.to_string(),
        span: Span::default(),
        severity: Severity::Warning,
        code,
    }
}

/// The old `is_lint_warning(message)` classified by exact/prefix text, so a
/// non-lint diagnostic worded exactly like a lint warning was printed. With
/// the code carried on the diagnostic, wording is irrelevant.
#[test]
fn lint_family_is_decided_by_code_not_message() {
    let lookalike = "Duplicate variable definition.";
    assert!(
        !synthetic(lookalike, AscCode::Uncoded).code.is_lint(),
        "message text must not decide the family"
    );
    assert!(
        !synthetic(
            "More than one argument named 'x' specified.",
            AscCode::Uncoded
        )
        .code
        .is_lint()
    );
    assert!(
        !synthetic("Assignment within conditional.", AscCode::Uncoded)
            .code
            .is_lint()
    );
    assert!(
        !synthetic("variable 'x' has no type declaration.", AscCode::Uncoded)
            .code
            .is_lint()
    );
    // Conversely a paraphrased message with a lint code is still lint.
    for code in [
        AscCode::NoTypeDecl,
        AscCode::AssignmentWithinConditional,
        AscCode::DuplicateArgumentNames,
        AscCode::DuplicateVariableDef,
    ] {
        assert!(
            synthetic("paraphrased text", code).code.is_lint(),
            "{code:?} must classify as lint regardless of wording"
        );
    }
}

/// Every warning emitted by the resolver's lint checks carries its ASC code;
/// the open-world "unresolved …" suspects stay `Uncoded` and silent.
#[test]
fn resolver_warnings_carry_codes_from_emission_site() {
    let src = r"
        package {
          public class LintCodes {
            public function LintCodes() {
              var d:int = 1;
              var d:int = 2;
              function dup(a:int, a:int):int { return a; }
              if (d = 1) {}
              var untyped;
            }
          }
        }
    ";
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("LintCodes.as", &program);
    let resolution = resolver.finish();
    let warnings: Vec<_> = resolution.warnings().collect();
    let codes: Vec<_> = warnings.iter().map(|d| d.code).collect();
    assert!(codes.contains(&AscCode::DuplicateVariableDef), "{codes:?}");
    assert!(
        codes.contains(&AscCode::DuplicateArgumentNames),
        "{codes:?}"
    );
    assert!(
        codes.contains(&AscCode::AssignmentWithinConditional),
        "{codes:?}"
    );
    assert!(codes.contains(&AscCode::NoTypeDecl), "{codes:?}");
    // Every resolver warning in this fixture belongs to the lint family.
    assert!(codes.iter().all(|code| code.is_lint()), "{codes:?}");
}

/// The undefined-property error carries `kError_UnfoundProperty` (1120) from
/// its emission site, so binding validation filters by code rather than by
/// the rendered `Access of undefined property …` prefix.
#[test]
fn undefined_property_code_is_stamped_at_emission() {
    let program = parse("package { public class U { public function f():void { trace(nope); } } }")
        .expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.set_strict(true);
    resolver.add_source("U.as", &program);
    let resolution = resolver.finish();
    let errors: Vec<_> = resolution.errors().collect();
    assert!(
        errors.iter().any(|d| {
            d.code == AscCode::UnfoundProperty && d.message == "Access of undefined property nope."
        }),
        "{errors:?}"
    );
}

/// Recovery decides from the two ASC codes, not from message prefixes. The
/// injected-squote shape emits the line-terminator code and swallows the
/// definition-keyword error; the remaining EOF errors are `Uncoded`.
#[test]
fn recovery_diagnostics_carry_asc_codes() {
    let src = "package {\npublic class MuAsInjectSquote {\n    public function MuAsInjectSquote() {}\n    public function run():String { return \"hi\"; }\n    private v'ar count:int = 0;\n    public function add(a:int, b:int = 2, ...rest):int {\n        var s:String = \"a\\tb\\nc\";\n        if (a > 0) { count += a; } else { count -= 1; }\n        for (var i:int = 0; i < 3; i++) { count += i; }\n        return count + b;\n    }\n}\n}\n";
    let errors = parse_all_with_defines(src, &[]).expect_err("must fail");
    assert_eq!(errors.len(), 3, "got {errors:?}");
    assert_eq!(
        errors[0].code,
        AscCode::LineTerminatorInStringLiteral,
        "{:?}",
        errors[0]
    );
    assert!(
        !errors
            .iter()
            .any(|e| e.code == AscCode::ExpectDefinitionKeywordAfterAttributes),
        "the attribute diagnostic must be swallowed by code, got {errors:?}"
    );
    assert!(
        errors[1..].iter().all(|e| e.code == AscCode::Uncoded),
        "{errors:?}"
    );
}
