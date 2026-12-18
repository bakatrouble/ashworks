//! `RuleId` tables (extracted from `lint` for the line
//! cap): the full rule list in appendix order and Royale's
//! option-name mapping.

use crate::asformat::lint::RuleId;

impl RuleId {
    /// Every rule, in the appendix (alphabetical) order.
    pub const ALL: [RuleId; 44] = [
        RuleId::ClassName,
        RuleId::ConstantName,
        RuleId::EmptyComment,
        RuleId::EmptyFunctionBody,
        RuleId::EmptyNestedBlock,
        RuleId::EmptyStatement,
        RuleId::FieldName,
        RuleId::FunctionName,
        RuleId::InterfaceName,
        RuleId::LineCommentPosition,
        RuleId::LocalVarParamName,
        RuleId::LocalVarShadowsField,
        RuleId::MaxBlockDepth,
        RuleId::MaxParams,
        RuleId::MissingAsDoc,
        RuleId::MissingConstructorSuper,
        RuleId::MissingNamespace,
        RuleId::MissingSemicolon,
        RuleId::MissingType,
        RuleId::MxmlEmptyAttr,
        RuleId::MxmlId,
        RuleId::NoAnyType,
        RuleId::NoBooleanEquality,
        RuleId::NoConstructorDispatch,
        RuleId::NoConstructorReturnType,
        RuleId::NoDuplicateKeys,
        RuleId::NoDynamicClass,
        RuleId::NoIfBoolean,
        RuleId::NoLeadingZero,
        RuleId::NoSparseArray,
        RuleId::NoStringEvent,
        RuleId::NoThisClosure,
        RuleId::NoTrace,
        RuleId::NoVoidOperator,
        RuleId::NoWildcardImport,
        RuleId::NoWith,
        RuleId::OverrideSuper,
        RuleId::PackageName,
        RuleId::StaticConstants,
        RuleId::StrictEquality,
        RuleId::SwitchDefault,
        RuleId::UnsafeNegation,
        RuleId::ValidTypeof,
        RuleId::VarsOnTop,
    ];

    /// Royale's option name for this rule (`empty-statement`, …).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            RuleId::ClassName => "class-name",
            RuleId::ConstantName => "constant-name",
            RuleId::EmptyComment => "empty-comment",
            RuleId::EmptyFunctionBody => "empty-function-body",
            RuleId::EmptyNestedBlock => "empty-nested-block",
            RuleId::EmptyStatement => "empty-statement",
            RuleId::FieldName => "field-name",
            RuleId::FunctionName => "function-name",
            RuleId::InterfaceName => "interface-name",
            RuleId::LineCommentPosition => "line-comment-position",
            RuleId::LocalVarParamName => "local-var-param-name",
            RuleId::LocalVarShadowsField => "local-var-shadows-field",
            RuleId::MaxBlockDepth => "max-block-depth",
            RuleId::MaxParams => "max-params",
            RuleId::MissingAsDoc => "missing-asdoc",
            RuleId::MissingConstructorSuper => "missing-constructor-super",
            RuleId::MissingNamespace => "missing-namespace",
            RuleId::MissingSemicolon => "missing-semicolon",
            RuleId::MissingType => "missing-type",
            RuleId::MxmlEmptyAttr => "mxml-empty-attr",
            RuleId::MxmlId => "mxml-id",
            RuleId::NoAnyType => "no-any-type",
            RuleId::NoBooleanEquality => "no-boolean-equality",
            RuleId::NoConstructorDispatch => "no-constructor-dispatch",
            RuleId::NoConstructorReturnType => "no-constructor-return-type",
            RuleId::NoDuplicateKeys => "no-duplicate-keys",
            RuleId::NoDynamicClass => "no-dynamic-class",
            RuleId::NoIfBoolean => "no-if-boolean",
            RuleId::NoLeadingZero => "no-leading-zero",
            RuleId::NoSparseArray => "no-sparse-array",
            RuleId::NoStringEvent => "no-string-event",
            RuleId::NoThisClosure => "no-this-closure",
            RuleId::NoTrace => "no-trace",
            RuleId::NoVoidOperator => "no-void-operator",
            RuleId::NoWildcardImport => "no-wildcard-import",
            RuleId::NoWith => "no-with",
            RuleId::OverrideSuper => "override-super",
            RuleId::PackageName => "package-name",
            RuleId::StaticConstants => "static-constants",
            RuleId::StrictEquality => "strict-equality",
            RuleId::SwitchDefault => "switch-default",
            RuleId::UnsafeNegation => "unsafe-negation",
            RuleId::ValidTypeof => "valid-typeof",
            RuleId::VarsOnTop => "vars-on-top",
        }
    }

    /// The rule named by Royale's option spelling, if it exists.
    #[must_use]
    pub fn from_name(name: &str) -> Option<RuleId> {
        RuleId::ALL.into_iter().find(|rule| rule.name() == name)
    }
}

/// Royale's `LineCommentPosition` enum (`above`/`beside`
/// spellings are the enum's `getPosition()` strings).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineCommentPosition {
    /// Comments must be on their own line above code.
    Above,
    /// Comments must share a line beside code.
    Beside,
}

impl LineCommentPosition {
    /// Royale's spelling (`above` / `beside`).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Above => "above",
            Self::Beside => "beside",
        }
    }

    /// Parse a spelling, case-insensitively (Royale's
    /// config setter uppercases before `valueOf`).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        if name.eq_ignore_ascii_case("above") {
            Some(Self::Above)
        } else if name.eq_ignore_ascii_case("beside") {
            Some(Self::Beside)
        } else {
            None
        }
    }
}
