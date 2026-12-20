//! `EmitError` Display text is the diagnostic surface downstream
//! (flex-compiler-core stringifies it into compile errors), so the
//! typed enum must render the historic `emit error: <message>`
//! strings verbatim.

use ash_abc_emit::EmitError;
use ash_asc_parser::lexer::Span;

fn span() -> Span {
    Span {
        offset: 3,
        len: 2,
        line: 1,
        column: 4,
    }
}

#[test]
fn emit_error_display_text_is_unchanged() {
    let cases: Vec<(EmitError, &str)> = vec![
        (
            EmitError::InvalidAssignmentTarget { span: span() },
            "emit error: invalid assignment target",
        ),
        (
            EmitError::DescendantOrFilterNotAssignable { span: span() },
            "emit error: descendant/filter is not assignable",
        ),
        (
            EmitError::ApplyTypeNotAssignable { span: span() },
            "emit error: applytype is not assignable",
        ),
        (
            EmitError::NotComputedSelector { span: span() },
            "emit error: not a computed selector",
        ),
        (
            EmitError::NotControlStatement,
            "emit error: not a control statement",
        ),
        (
            EmitError::ApplyTypeNotProperty { span: span() },
            "emit error: applytype is not a property",
        ),
        (
            EmitError::BadNumericLiteral {
                raw: "12x".to_string(),
                span: span(),
            },
            "emit error: bad numeric literal `12x`",
        ),
        (
            EmitError::BadTypenameIndex { index: 9 },
            "emit error: bad typename index",
        ),
        (
            EmitError::UnboundLabel { label: 4 },
            "emit error: unbound label 4",
        ),
        (
            EmitError::BranchOffsetOutOfRange,
            "emit error: branch offset out of s24 range",
        ),
        (
            EmitError::NotQualifiedCall { span: span() },
            "emit error: not a qualified call",
        ),
        (
            EmitError::CannotDeleteSuperProperty { span: span() },
            "emit error: cannot delete super property",
        ),
        (
            EmitError::NotDeclarationStatement,
            "emit error: not a declaration statement",
        ),
        (
            EmitError::NotJumpStatement,
            "emit error: not a jump statement",
        ),
        (
            EmitError::BreakUnknownLabel {
                name: "done".to_string(),
                span: span(),
            },
            "emit error: break of unknown label `done`",
        ),
        (
            EmitError::BreakOutsideLoop { span: span() },
            "emit error: break outside loop",
        ),
        (
            EmitError::ContinueUnknownLabel {
                name: "done".to_string(),
                span: span(),
            },
            "emit error: continue of unknown label `done`",
        ),
        (
            EmitError::ContinueNonLoopLabel {
                name: "done".to_string(),
                span: span(),
            },
            "emit error: continue of non-loop label `done`",
        ),
        (
            EmitError::ContinueOutsideLoop { span: span() },
            "emit error: continue outside loop",
        ),
    ];
    for (err, expected) in cases {
        assert_eq!(err.to_string(), expected);
    }
}
