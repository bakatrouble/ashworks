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
        )
    }
}
