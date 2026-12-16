//! Structured ASC diagnostic codes carried from the emission site.
//!
//! The reference ASC does not decide what a diagnostic *is* by reading its
//! rendered text: every problem is created with a numeric `kWarning_*` /
//! `kError_*` code from `WarningConstants.java` / `ErrorConstants.java`,
//! and the text is only a localized rendering of that code. The codes below
//! are the ones this frontend needs in order to classify a diagnostic
//! without inspecting `message`:
//!
//! * `kWarning_NoTypeDecl_specific` = 1009 — `WarningConstants.java:559`,
//!   rendered at `WarningConstants.java:693`.
//! * `kWarning_AssignmentWithinConditional` = 1100 —
//!   `WarningConstants.java:85`, rendered at `WarningConstants.java:730`
//!   (`_specific` = 1101, `:86` / `:731`).
//! * `kWarning_DuplicateArgumentNames_specific` = 3584 —
//!   `WarningConstants.java:475`, rendered at `WarningConstants.java:1185`.
//! * `kWarning_DuplicateVariableDef` = 3596 — `WarningConstants.java:487`,
//!   rendered at `WarningConstants.java:1197` (`_specific` = 3597, `:488`).
//! * `kError_Parser_ExpectingAnnotatableDirectiveAfterAttributes` = 1071 —
//!   `ErrorConstants.java:76`, rendered at `ErrorConstants.java:281`.
//! * `kError_UnfoundProperty` = 1120 — `ErrorConstants.java:113`, rendered at
//!   `ErrorConstants.java:318`.
//! * `kError_ConflictingInheritedNameInNamespace` = 1152 —
//!   `ErrorConstants.java:143`, rendered at `ErrorConstants.java:348`.
//! * `kError_ImplicitCoercisionOfUnrelatedType` = 1067 —
//!   `ErrorConstants.java:73`, rendered at `ErrorConstants.java:278`;
//!   `kError_ImplicitCoercionToSubtype` = 1118 — `ErrorConstants.java:111`,
//!   rendered at `ErrorConstants.java:316`.
//! * `kError_IncompatibleDefaultValue` = 1184 — `ErrorConstants.java:170`,
//!   rendered at `ErrorConstants.java:375`.
//! * `kWarning_BadBoolAssignment_specific` = 3591 —
//!   `WarningConstants.java:482`, rendered at `WarningConstants.java:1192`.
//! * `kError_Lexical_LineTerminatorInSingleQuotedStringLiteral` = 1094 —
//!   `ErrorConstants.java:91`, rendered at `ErrorConstants.java:296`
//!   (double-quoted form 1095, `:92` / `:297`).

/// An ASC diagnostic code, stamped when the diagnostic is emitted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AscCode {
    /// The diagnostic carries no ASC code relevant to classification.
    #[default]
    Uncoded,
    /// `kWarning_NoTypeDecl_specific` (1009).
    NoTypeDecl,
    /// `kWarning_AssignmentWithinConditional` (1100/1101).
    AssignmentWithinConditional,
    /// `kWarning_DuplicateArgumentNames_specific` (3584).
    DuplicateArgumentNames,
    /// `kWarning_DuplicateVariableDef` (3596/3597).
    DuplicateVariableDef,
    /// `kError_Parser_ExpectingAnnotatableDirectiveAfterAttributes` (1071).
    ExpectDefinitionKeywordAfterAttributes,
    /// `kError_Lexical_LineTerminatorIn{ Single, Double }QuotedStringLiteral`
    /// (1094/1095).
    LineTerminatorInStringLiteral,
    /// `kError_UnfoundProperty` (1120) — bare `Access of undefined property`.
    UnfoundProperty,
    /// `kError_ConflictingInheritedNameInNamespace` (1152) — a
    /// `var`/`const` definition whose name matches an inherited slot
    /// (`FlowAnalyzer.java:3433-3436`).
    ConflictingInheritedName,
    /// `kError_ImplicitCoercisionOfUnrelatedType` (1067) —
    /// `Context.coerce` unrelated-type error (`Context.java:788`).
    ImplicitCoercion,
    /// `kError_ImplicitCoercionToSubtype` (1118) — `Context.coerce`
    /// widening-cast error (`Context.java:778`).
    ImplicitCoercionToSubtype,
    /// `kError_IncompatibleDefaultValue` (1184) — class-member
    /// initializer constant incompatible with the declared type
    /// (`ConstantEvaluator.java:2648`).
    IncompatibleDefaultValue,
    /// `kWarning_BadBoolAssignment_specific` (3591) — non-Boolean value
    /// flowing into a Boolean slot (`LintEvaluator.java:902`).
    BadBoolAssignment,
    /// `kWarning_BadNullAssignment_specific` (1103) — `null` flowing
    /// into a numeric/Boolean slot (`LintEvaluator.java:896,1317`).
    BadNullAssignment,
    /// `kWarning_BadNullComparision_specific` (1097) — comparison of a
    /// Boolean value with `null` (`LintEvaluator.java:1159`).
    BadNullComparison,
    /// `kWarning_BadUndefinedComparision_specific` (1013) — comparison
    /// of a typed value with `undefined` (`LintEvaluator.java:1148`).
    BadUndefinedComparison,
    /// `kError_IncompatableValueComparison` (1176) — comparison of a
    /// numeric value with `null` (`ConstantEvaluator.java:1627-1641`).
    IncompatibleValueComparison,
    /// `kError_NonConstantParamInitializer` (1047) — parameter default
    /// is not a compile-time constant (`ConstantEvaluator.java:3230`).
    NonConstantParamInitializer,
    /// `kWarning_NegativeUintLiteral` (1092) — negative number literal
    /// flowing into a `uint` slot (`LintEvaluator.java:1307,1638`).
    NegativeUintLiteral,
    /// `kError_IncompatibleOverride` (1023) — override with
    /// incompatible kind/access/signature (`FlowAnalyzer.java:
    /// 3780,3787`; `ConstantEvaluator.java:2789`).
    IncompatibleOverride,
    /// `kError_OverrideOfFuncNotMarkedForOverride` (1024) — function
    /// overriding an inherited slot without `override`
    /// (`FlowAnalyzer.java:3814`).
    OverrideNotMarked,
    /// `kError_OverrideNotFound` (1020) — `override` with no matching
    /// inherited slot (`FlowAnalyzer.java:3891`).
    OverrideNotFound,
    /// `kError_OverrideFinalAccessor` (1022) — overriding a final
    /// getter/setter (`FlowAnalyzer.java:3798`).
    OverrideFinalAccessor,
    /// `kError_FinalMethodRedefinition` (1025) — redefining a final
    /// method (`FlowAnalyzer.java:3800`).
    FinalMethodRedefinition,
    /// `kError_AccessorTypesMustMatch` (1053) — getter/setter pair
    /// type disagreement (`ConstantEvaluator.java:2716`).
    AccessorTypesMustMatch,
    /// `kError_InvalidFinalUsage` (1132) — `final` on a var or a
    /// non-method (`FlowAnalyzer.java:3043`, `:3673`).
    InvalidFinalUsage,
    /// `kError_InvalidDynamic` (1134) — `dynamic` on a var
    /// (`FlowAnalyzer.java:3038`).
    InvalidDynamic,
    /// `kError_InvalidOverrideUsage` (1143) — `override` on a var
    /// (`FlowAnalyzer.java:3048`).
    InvalidOverrideUsage,
    /// `kError_VirtualVars` (1033) — `virtual` on a var
    /// (`FlowAnalyzer.java:3202`).
    VirtualVars,
    /// `kError_NativeVars` (1034) — `native` on a var
    /// (`FlowAnalyzer.java:3198`).
    NativeVars,
    /// `kError_VarIsFinalAndVirtual` (1035) — `final`+`virtual` var
    /// (`FlowAnalyzer.java:3194`).
    VarIsFinalAndVirtual,
    /// `kError_WrongNumberOfArguments` (1136) — too few arguments
    /// (`ConstantEvaluator.java:2196`).
    WrongNumberOfArguments,
    /// `kError_TooManyArguments` — too many arguments
    /// (`ConstantEvaluator.java:2196`).
    TooManyArguments,
    /// `kWarning_MissingNamespaceDecl_specific` (1085) — definition
    /// without an access modifier at package/class level
    /// (`LintEvaluator.java:1828`, `:1873`, `:2442`).
    MissingNamespaceDecl,
    /// `Duplicate function definition.` / same-class trait
    /// incompatibility (declaration-merge family).
    DuplicateFunctionDefinition,
    /// `Duplicate class definition: X.`
    DuplicateClassDefinition,
    /// `Duplicate interface definition: X.`
    DuplicateInterfaceDefinition,
    /// `A conflict exists with definition X in namespace internal.`
    /// (same-scope `var`/`const` redefinition, `FlowAnalyzer.java:3446`).
    ConflictingNameInNamespace,
    /// Unresolved import (`resolveImportStatements` family; the
    /// driver resolves imports, generated-unit script checks skip it).
    UnresolvedImport,
    /// Strict undefined-method errors (1119 bare / 1061 through a
    /// reference, `ErrorConstants.java:120`/`:59`).
    UndefinedMethod,
    /// `kError_Strict_UndefinedProperty` (1062) — possibly-undefined
    /// property through a statically-typed reference.
    StrictUndefinedProperty,
    /// `kError_UnknownType` (1046) — type name not found in a closed
    /// world (`ErrorConstants.java:51`).
    UnknownType,
    /// `kError_PropertyIsReadOnly` (1059) — assignment to a
    /// getter-only property (`ConstantEvaluator.java:973-1004`,
    /// rendered `ErrorConstants.java:68,273`).
    PropertyIsReadOnly,
    /// `kError_InvalidIncrementOperand` (1107) — `++` on a
    /// getter-only/method slot (`ConstantEvaluator.java:1495-1500`).
    InvalidIncrementOperand,
    /// `kError_InvalidDecrementOperand` (1108) — `--` twin.
    InvalidDecrementOperand,
    /// `kError_AssignmentToConstVar` (1049) — assignment to a
    /// const slot (`ConstantEvaluator.java:969-971`, rendered
    /// `ErrorConstants.java:61,266`).
    AssignmentToConstVar,
    /// `kError_InaccessiblePropertyReference` (1178) — bare
    /// assignment/load naming a getter-only member of the enclosing
    /// instance (`ConstantEvaluator.java:1286-1292`, rendered
    /// `ErrorConstants.java:165,370`).
    InaccessiblePropertyReference,
    /// `kError_InaccessibleMethodReference` (1195) — calling a member
    /// that is not callable (`ConstantEvaluator.java:561-562`).
    InaccessibleMethodReference,
    /// `kError_AssignmentToDefinedFunction` (1168) — assignment to a
    /// defined function/method or a null-initialized `Function` const
    /// (`ConstantEvaluator.java:947-967,980-998`, rendered
    /// `ErrorConstants.java:157,362`).
    AssignmentToDefinedFunction,
    /// `kError_AssignmentToDefinedClass` (1188) — assignment to a
    /// null-initialized `Class` const
    /// (`ConstantEvaluator.java:935-945`, rendered
    /// `ErrorConstants.java:172,377`).
    AssignmentToDefinedClass,
    /// `kError_InvalidSuperExpression` (1006) — a `super` expression
    /// outside class instance methods
    /// (`FlowAnalyzer.java:5791-5802`).
    InvalidSuperExpression,
    /// `kError_InvalidSuperStatement` (1007) — a `super()` statement
    /// outside class instance constructors
    /// (`FlowAnalyzer.java:5815-5851`).
    InvalidSuperStatement,
}

impl AscCode {
    /// `kError_UnfoundProperty` when `unfound`, else no classification code.
    #[must_use]
    pub const fn unfound_property(unfound: bool) -> Self {
        if unfound {
            Self::UnfoundProperty
        } else {
            Self::Uncoded
        }
    }

    /// Whether this code belongs to the `LintEvaluator` family the reference
    /// prints from its warning channel. This is a property of the code, never
    /// of the rendered message.
    #[must_use]
    pub const fn is_lint(self) -> bool {
        matches!(
            self,
            Self::NoTypeDecl
                | Self::AssignmentWithinConditional
                | Self::DuplicateArgumentNames
                | Self::DuplicateVariableDef
                | Self::BadBoolAssignment
                | Self::BadNullAssignment
                | Self::BadNullComparison
                | Self::BadUndefinedComparison
                | Self::NegativeUintLiteral
                | Self::MissingNamespaceDecl
        )
    }
}
