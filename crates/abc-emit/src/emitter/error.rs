//! Typed emitter failures (`EmitError`) and their spans.

/// Emitter failure (an AST shape the emitter refuses, not a crash).
/// Each variant carries the source span where the failing site has
/// one; `Display` keeps the historic `emit error: <message>` text
/// verbatim so diagnostics built from it are unchanged.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum EmitError {
    /// Store/load target is not a name, member, or qualified shape.
    #[error("emit error: invalid assignment target")]
    InvalidAssignmentTarget { span: ash_asc_parser::lexer::Span },
    /// `a.desc::x = v` / `a.(cond) = v`: selector is not assignable.
    #[error("emit error: descendant/filter is not assignable")]
    DescendantOrFilterNotAssignable { span: ash_asc_parser::lexer::Span },
    /// `a.Vector.<int> = v`: apply-type selector is not assignable.
    #[error("emit error: applytype is not assignable")]
    ApplyTypeNotAssignable { span: ash_asc_parser::lexer::Span },
    /// A call shape was lowered through the computed-call path but
    /// its selector is not a computed key.
    #[error("emit error: not a computed selector")]
    NotComputedSelector { span: ash_asc_parser::lexer::Span },
    /// Statement dispatch fell through the control-flow arm.
    #[error("emit error: not a control statement")]
    NotControlStatement,
    /// `a.Vector.<int>` used where a property multiname is required.
    #[error("emit error: applytype is not a property")]
    ApplyTypeNotProperty { span: ash_asc_parser::lexer::Span },
    /// Numeric literal text failed every parse form `gen_number` tries.
    #[error("emit error: bad numeric literal `{raw}`")]
    BadNumericLiteral {
        raw: String,
        span: ash_asc_parser::lexer::Span,
    },
    /// Multiname pool index was out of range.
    #[error("emit error: bad typename index")]
    BadTypenameIndex { index: u32 },
    /// A branch patch targets a bytecode label that was never bound.
    #[error("emit error: unbound label {label}")]
    UnboundLabel { label: usize },
    /// A resolved branch displacement does not fit the s24 field.
    #[error("emit error: branch offset out of s24 range")]
    BranchOffsetOutOfRange,
    /// Statement-position qualified call whose callee is not one.
    #[error("emit error: not a qualified call")]
    NotQualifiedCall { span: ash_asc_parser::lexer::Span },
    /// `delete super.x` has no emitter shape.
    #[error("emit error: cannot delete super property")]
    CannotDeleteSuperProperty { span: ash_asc_parser::lexer::Span },
    /// Statement dispatch fell through the declaration arm.
    #[error("emit error: not a declaration statement")]
    NotDeclarationStatement,
    /// Statement dispatch fell through the jump-statement arm.
    #[error("emit error: not a jump statement")]
    NotJumpStatement,
    /// `break <label>` names a label no enclosing statement binds.
    #[error("emit error: break of unknown label `{name}`")]
    BreakUnknownLabel {
        name: String,
        span: ash_asc_parser::lexer::Span,
    },
    /// Unlabeled `break` with no enclosing loop.
    #[error("emit error: break outside loop")]
    BreakOutsideLoop { span: ash_asc_parser::lexer::Span },
    /// `continue <label>` names a label no enclosing statement binds.
    #[error("emit error: continue of unknown label `{name}`")]
    ContinueUnknownLabel {
        name: String,
        span: ash_asc_parser::lexer::Span,
    },
    /// `continue <label>` names a label that is not a loop.
    #[error("emit error: continue of non-loop label `{name}`")]
    ContinueNonLoopLabel {
        name: String,
        span: ash_asc_parser::lexer::Span,
    },
    /// Unlabeled `continue` with no enclosing loop.
    #[error("emit error: continue outside loop")]
    ContinueOutsideLoop { span: ash_asc_parser::lexer::Span },
    /// `instr_ir::lower_leaf` met a non-leaf expression shape
    /// (R4 first slice covers leaves only; see `instr_ir` docs).
    #[error("emit error: no Instr leaf lowering for {kind}")]
    UnsupportedInstrLeaf {
        span: ash_asc_parser::lexer::Span,
        kind: &'static str,
    },
    /// `instr_ir::encode` met a repeated `Label` definition.
    #[error("emit error: duplicate instr label {label}")]
    DuplicateInstrLabel { label: u32 },
}
