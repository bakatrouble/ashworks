//! The AS3 linter (FLEX-21 slices 2–5): Royale's default-enabled
//! rule set over the slice-1 trivia/token layer plus
//! `asc-frontend`'s parser AST, with Royale's
//! `// @linter:off` / `// @linter:on` suppression directives
//! (slice 3, `lint_suppress`), `aslint-config.xml` loading
//! (slice 4, `lint_config`) and `ignore-parsing-problems`
//! (slice 5, [`LintOptions::ignore_parsing_problems`]).
//!
//! Audit summary (full table in `docs/workflow/formatter-linter.md`):
//! all eight default-enabled Royale rules are syntactic — Royale's
//! own implementations are token visitors (`empty-statement`,
//! `no-with`) or node visitors over syntactic node shapes (the
//! other six) — so none needs the semantic `Resolver`, and none is
//! blocked on a missing API. Token-level rules live in
//! `lint_tokens`; the AST walker in `lint_ast` calls the rule
//! checks in `lint_checks`. Rule semantics
//! mirror the Royale rule sources cited in the doc; the two
//! documented deviations are `no-leading-zero` (raw literal text
//! instead of Royale's canonical numeric value) and
//! `empty-statement` inside parentheses (for-header separators are
//! not statements).

use crate::lint_suppress::Suppressions;
use crate::{lint_ast, lint_tokens};
use asc_frontend::parser::parse;
use std::collections::BTreeSet;

/// One linter rule. The names are Royale's `aslint` option names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuleId {
    /// `class-name`: class names match `^[A-Z][a-zA-Z0-9]*$`.
    ClassName,
    /// `constant-name`: constant names match
    /// `^[A-Z][A-Z0-9]*(_[A-Z0-9]+)*$`.
    ConstantName,
    /// `empty-comment`: comments must not be empty.
    EmptyComment,
    /// `empty-function-body`: function bodies must not be empty.
    EmptyFunctionBody,
    /// `empty-nested-block`: nested blocks must not be empty.
    EmptyNestedBlock,
    /// `empty-statement`: a `;` statement.
    EmptyStatement,
    /// `field-name`: field names match `^_?[a-z][a-zA-Z0-9]*$`.
    FieldName,
    /// `function-name`: function names match
    /// `^[a-z][a-zA-Z0-9]*$`.
    FunctionName,
    /// `interface-name`: interface names match
    /// `^I[A-Z][a-zA-Z0-9]*$`.
    InterfaceName,
    /// `max-block-depth`: nested block depth limit (integer
    /// option, see `LintOptions::max_block_depth`).
    MaxBlockDepth,
    /// `max-params`: parameter count limit (integer option,
    /// see `LintOptions::max_params`).
    MaxParams,
    /// `missing-asdoc`: public APIs must have ASDoc comments.
    MissingAsDoc,
    /// `missing-constructor-super`: constructors must call
    /// `super()`.
    MissingConstructorSuper,
    /// `missing-namespace`: declarations need a namespace.
    MissingNamespace,
    /// `missing-type`: variables/params/returns need types.
    MissingType,
    /// `no-any-type`: the `*` type must not be used.
    NoAnyType,
    /// `no-boolean-equality`: `==`/`!=` against `true`/`false`.
    NoBooleanEquality,
    /// `no-constructor-return-type`: constructors must not
    /// specify a return type.
    NoConstructorReturnType,
    /// `no-duplicate-keys`: duplicate object-literal keys.
    NoDuplicateKeys,
    /// `no-dynamic-class`: classes must not be `dynamic`.
    NoDynamicClass,
    /// `no-if-boolean`: `if (true)` / `if (false)`.
    NoIfBoolean,
    /// `no-leading-zero`: numbers with a leading `0`.
    NoLeadingZero,
    /// `no-sparse-array`: empty slots in array literals.
    NoSparseArray,
    /// `no-trace`: bare `trace()` calls.
    NoTrace,
    /// `no-void-operator`: the `void` operator.
    NoVoidOperator,
    /// `no-wildcard-import`: wildcard imports.
    NoWildcardImport,
    /// `no-with`: `with` statements.
    NoWith,
    /// `override-super`: overrides must contain more than a
    /// `super.<name>()` call.
    OverrideSuper,
    /// `package-name`: package names match
    /// `^[a-z][a-zA-Z0-9]*(\.[a-z][a-zA-Z0-9]*)*$`.
    PackageName,
    /// `static-constants`: class constants must be `static`.
    StaticConstants,
    /// `strict-equality`: require `===`/`!==`.
    StrictEquality,
    /// `switch-default`: switch statements need `default`.
    SwitchDefault,
    /// `unsafe-negation`: `!x in y` / `is` / `instanceof` hazards.
    UnsafeNegation,
    /// `valid-typeof`: invalid strings compared with `typeof`.
    ValidTypeof,
    /// `vars-on-top`: locals declared at function top.
    VarsOnTop,
}

impl RuleId {
    /// Every rule, in the appendix (alphabetical) order.
    pub const ALL: [RuleId; 35] = [
        RuleId::ClassName,
        RuleId::ConstantName,
        RuleId::EmptyComment,
        RuleId::EmptyFunctionBody,
        RuleId::EmptyNestedBlock,
        RuleId::EmptyStatement,
        RuleId::FieldName,
        RuleId::FunctionName,
        RuleId::InterfaceName,
        RuleId::MaxBlockDepth,
        RuleId::MaxParams,
        RuleId::MissingAsDoc,
        RuleId::MissingConstructorSuper,
        RuleId::MissingNamespace,
        RuleId::MissingType,
        RuleId::NoAnyType,
        RuleId::NoBooleanEquality,
        RuleId::NoConstructorReturnType,
        RuleId::NoDuplicateKeys,
        RuleId::NoDynamicClass,
        RuleId::NoIfBoolean,
        RuleId::NoLeadingZero,
        RuleId::NoSparseArray,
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
            RuleId::MaxBlockDepth => "max-block-depth",
            RuleId::MaxParams => "max-params",
            RuleId::MissingAsDoc => "missing-asdoc",
            RuleId::MissingConstructorSuper => "missing-constructor-super",
            RuleId::MissingNamespace => "missing-namespace",
            RuleId::MissingType => "missing-type",
            RuleId::NoAnyType => "no-any-type",
            RuleId::NoBooleanEquality => "no-boolean-equality",
            RuleId::NoConstructorReturnType => "no-constructor-return-type",
            RuleId::NoDuplicateKeys => "no-duplicate-keys",
            RuleId::NoDynamicClass => "no-dynamic-class",
            RuleId::NoIfBoolean => "no-if-boolean",
            RuleId::NoLeadingZero => "no-leading-zero",
            RuleId::NoSparseArray => "no-sparse-array",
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

/// Which rules are on, and how parse failures are handled. The
/// default is Royale's default-enabled set: exactly the eight
/// default-on rules (Royale enables exactly these out of the
/// box; see the doc appendix). The remaining rules
/// (`RuleId::ALL` minus those eight) are off until `--enable`
/// or a config file turns them on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintOptions {
    /// The active rule set.
    pub enabled: BTreeSet<RuleId>,
    /// Royale's `ignore-parsing-problems` (slice 5): when `true`,
    /// an unparseable source lints to an empty result instead of
    /// failing with [`ParseFailure`]. Default `false`, following
    /// Royale's code (`Configuration.java` field initializer)
    /// over its docs page, which claims `true` — see
    /// `docs/workflow/formatter-linter.md` §7 addendum.
    pub ignore_parsing_problems: bool,
    /// Threshold for `max-params` (`None` = rule off unless
    /// also present in `enabled` via a bare `--enable`, which
    /// substitutes the Royale rule default — see
    /// `set_int_rule`).
    pub max_params: Option<u32>,
    /// Threshold for `max-block-depth` (same convention).
    pub max_block_depth: Option<u32>,
}

impl Default for LintOptions {
    fn default() -> Self {
        Self {
            max_params: None,
            max_block_depth: None,
            enabled: [
                RuleId::EmptyStatement,
                RuleId::NoDuplicateKeys,
                RuleId::NoIfBoolean,
                RuleId::NoLeadingZero,
                RuleId::NoSparseArray,
                RuleId::NoWith,
                RuleId::UnsafeNegation,
                RuleId::ValidTypeof,
            ]
            .into_iter()
            .collect(),
            ignore_parsing_problems: false,
        }
    }
}

impl LintOptions {
    /// Start from the defaults and turn `rule` off.
    #[must_use]
    pub fn without(mut self, rule: RuleId) -> Self {
        self.enabled.remove(&rule);
        self
    }

    /// Only `rules` are on (an empty slice lints nothing).
    #[must_use]
    pub fn only(rules: &[RuleId]) -> Self {
        Self {
            max_params: None,
            max_block_depth: None,
            enabled: rules.iter().copied().collect(),
            ignore_parsing_problems: false,
        }
    }

    /// Whether `rule` is on.
    #[must_use]
    pub fn is_enabled(&self, rule: RuleId) -> bool {
        self.enabled.contains(&rule)
    }
}

/// One lint finding (or, with `rule: None`, a parse failure rendered
/// by the CLI layer).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// The rule that fired; `None` for a parse failure.
    pub rule: Option<RuleId>,
    /// Byte offset of the finding (sort key, then line/column).
    pub offset: usize,
    /// 1-based line.
    pub line: u32,
    /// 1-based column.
    pub column: u32,
    /// Human-readable message (Royale's problem descriptions where
    /// the rule mirrors Royale).
    pub message: String,
}

impl Diagnostic {
    /// The machine-readable rule token (`no-with`, or `parse-error`
    /// for a parse failure).
    #[must_use]
    pub fn rule_name(&self) -> &'static str {
        self.rule.map_or("parse-error", RuleId::name)
    }

    /// Render as `path:line:column: rule: message`.
    #[must_use]
    pub fn render(&self, path: &str) -> String {
        format!(
            "{}:{}:{}: {}: {}",
            path,
            self.line,
            self.column,
            self.rule_name(),
            self.message
        )
    }

    pub(crate) fn at(rule: RuleId, span: asc_frontend::lexer::Span, message: String) -> Self {
        Self {
            rule: Some(rule),
            offset: span.offset,
            line: span.line,
            column: span.column,
            message,
        }
    }
}

/// A source that did not lex or parse. Carrying the first
/// diagnostic from the same `parse()` pipeline the formatter gates
/// on, so a lint run never panics or silently skips a bad file:
/// the CLI renders it as a `parse-error` diagnostic.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[error("{line}:{column}: {message}")]
pub struct ParseFailure {
    /// Byte offset of the failure.
    pub offset: usize,
    /// 1-based line.
    pub line: u32,
    /// 1-based column.
    pub column: u32,
    /// The parser/lexer message (without the position prefix).
    pub message: String,
}

impl ParseFailure {
    fn from_parse(err: asc_frontend::parser::ParseError) -> Self {
        Self {
            offset: err.offset,
            line: err.line,
            column: err.column,
            message: err.message,
        }
    }

    fn from_lex(err: asc_frontend::lexer::LexError) -> Self {
        Self {
            offset: err.offset,
            line: err.line,
            column: err.column,
            message: err.message,
        }
    }

    /// This failure as a renderable diagnostic (`rule: None`).
    #[must_use]
    pub fn diagnostic(&self) -> Diagnostic {
        Diagnostic {
            rule: None,
            offset: self.offset,
            line: self.line,
            column: self.column,
            message: self.message.clone(),
        }
    }
}

/// Lint one AS3 compilation unit. Fails with the first lex/parse
/// diagnostic when the input does not parse (never a partial
/// result), unless `opts.ignore_parsing_problems` is set — then
/// an unparseable source returns an empty result (slice 5; no
/// partial-AST linting, unlike Royale's repairing parser). On
/// success returns every finding from the enabled rules that is
/// not suppressed by a `// @linter:off` directive (see
/// `lint_suppress`), sorted by offset, then line/column, then
/// rule name, then message — deterministic for a given input
/// and options.
pub fn lint_source(src: &str, opts: &LintOptions) -> Result<Vec<Diagnostic>, ParseFailure> {
    // Same parse gate as the formatter: `parse` maps lex
    // diagnostics to `ParseError`, and a successful parse implies
    // the strict tokenize below also succeeds (the `from_lex`
    // mapping is defensive only).
    let program = match parse(src) {
        Ok(program) => program,
        Err(_) if opts.ignore_parsing_problems => return Ok(Vec::new()),
        Err(err) => return Err(ParseFailure::from_parse(err)),
    };
    let toks = match asc_frontend::lexer::tokenize(src) {
        Ok(toks) => toks,
        Err(_) if opts.ignore_parsing_problems => return Ok(Vec::new()),
        Err(err) => return Err(ParseFailure::from_lex(err)),
    };
    // Slice 3: directives never suppress parse failures (only
    // `ignore_parsing_problems`, above, turns one into an empty
    // result), only rule findings.
    let suppressions = Suppressions::from_source(src, &toks);
    let comments = crate::lint_comments::comments_in(src, &toks);
    let mut out = Vec::new();
    lint_tokens::lint_tokens(&toks, opts, &suppressions, &mut out);
    crate::lint_comments::check_empty_comments(opts, &mut out, &suppressions, &comments);
    lint_ast::lint_ast(
        &program,
        &toks,
        src,
        comments,
        opts,
        &suppressions,
        &mut out,
    );
    out.sort_by(|a, b| {
        a.offset
            .cmp(&b.offset)
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.column.cmp(&b.column))
            .then_with(|| a.rule_name().cmp(b.rule_name()))
            .then_with(|| a.message.cmp(&b.message))
    });
    Ok(out)
}
