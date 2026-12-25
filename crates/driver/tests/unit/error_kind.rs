//! `SubCompilerFailed` carries the structural reason so the CLI's recovery
//! path need not match the rendered message text.

use ash_resolve::{CompileError, Stage, SubCompilerFailureKind};

#[test]
fn sub_compiler_failure_carries_prolog_kind_independently_of_message() {
    let prolog = CompileError::SubCompilerFailed {
        stage: Stage::Generate,
        source: "Main.mxml".to_string(),
        message: "XML error: content is not allowed in prolog".to_string(),
        kind: SubCompilerFailureKind::PrologRejected,
        records: Vec::new(),
    };
    let other = CompileError::SubCompilerFailed {
        stage: Stage::Generate,
        source: "Main.mxml".to_string(),
        // Same rendered text, different kind: the kind must win.
        message: "XML error: content is not allowed in prolog".to_string(),
        kind: SubCompilerFailureKind::Other,
        records: Vec::new(),
    };
    assert!(matches!(
        prolog,
        CompileError::SubCompilerFailed {
            kind: SubCompilerFailureKind::PrologRejected,
            ..
        }
    ));
    assert!(matches!(
        other,
        CompileError::SubCompilerFailed {
            kind: SubCompilerFailureKind::Other,
            ..
        }
    ));
    assert_eq!(prolog.to_string(), other.to_string());
}
