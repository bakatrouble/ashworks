//! Diagnostic rendering (`CompilerHandler` / `SanityCompilerHandler`
//! / `LintEvaluator` coach report).

use std::fmt::Write as _;

use asc_frontend::diag::AscCode;
use asc_frontend::lexer::Span;
use asc_frontend::semantics::Severity;

/// One rendered diagnostic row.
#[derive(Clone)]
pub struct DiagRow {
    pub code: Option<i32>,
    pub message: String,
    pub file: String,
    /// 1-based line; `-1` suppresses the position line.
    pub line: i32,
    pub col: i32,
    pub source: String,
    /// Sanity-style error arguments (`Context.error` arg1..arg3);
    /// empty unless the emitting phase knows the reference values.
    pub arg1: String,
    pub arg2: String,
    pub arg3: String,
}

impl DiagRow {
    #[must_use]
    pub fn new(code: Option<i32>, message: String, file: &str, span: Span, source: &str) -> Self {
        Self {
            code,
            message,
            file: file.to_string(),
            line: i32::try_from(span.line).unwrap_or(i32::MAX),
            col: i32::try_from(span.column).unwrap_or(i32::MAX),
            source: source.to_string(),
            arg1: String::new(),
            arg2: String::new(),
            arg3: String::new(),
        }
    }

    #[must_use]
    pub fn unpositioned(code: Option<i32>, message: String) -> Self {
        Self {
            code,
            message,
            file: String::new(),
            line: -1,
            col: -1,
            source: String::new(),
            arg1: String::new(),
            arg2: String::new(),
            arg3: String::new(),
        }
    }

    /// Attach the first sanity argument (the reference passes the
    /// offending name there for the name-carrying error codes).
    #[must_use]
    pub fn with_arg1(mut self, arg1: &str) -> Self {
        self.arg1 = arg1.to_string();
        self
    }
}

/// Numeric ASC code for a diagnostic code where the reference code
/// is known from `ErrorConstants.java` / `WarningConstants.java`.
#[must_use]
pub fn asc_code_number(code: AscCode) -> Option<i32> {
    Some(match code {
        AscCode::NoTypeDecl => 1009,
        AscCode::AssignmentWithinConditional => 1100,
        AscCode::DuplicateArgumentNames => 3584,
        AscCode::DuplicateVariableDef => 3596,
        AscCode::ExpectDefinitionKeywordAfterAttributes => 1071,
        AscCode::LineTerminatorInStringLiteral => 1094,
        AscCode::UnfoundProperty => 1120,
        AscCode::ConflictingInheritedName => 1152,
        AscCode::ImplicitCoercion => 1067,
        AscCode::ImplicitCoercionToSubtype => 1118,
        AscCode::IncompatibleDefaultValue => 1184,
        AscCode::BadBoolAssignment => 3591,
        AscCode::BadNullAssignment => 1103,
        AscCode::BadNullComparison => 1097,
        AscCode::BadUndefinedComparison => 1013,
        AscCode::IncompatibleValueComparison => 1176,
        AscCode::NonConstantParamInitializer => 1047,
        AscCode::NegativeUintLiteral => 1092,
        AscCode::IncompatibleOverride => 1023,
        AscCode::OverrideNotMarked => 1024,
        AscCode::WrongNumberOfArguments => 1136,
        AscCode::TooManyArguments => 1137,
        AscCode::MissingNamespaceDecl => 1085,
        // asc-alone strict bare-call code (`kError_Strict_PlainUndefinedMethod`
        // renders 1180 in the embedding compiler; the flex driver
        // family uses 1119 — this crate renders asc shapes).
        AscCode::UndefinedMethod => 1180,
        AscCode::StrictUndefinedProperty => 1062,
        AscCode::InaccessibleMethodReference => 1195,
        AscCode::UnknownType => 1046,
        AscCode::DuplicateClassDefinition => 1018,
        AscCode::DuplicateInterfaceDefinition => 1129,
        _ => return None,
    })
}

/// Message-keyed codes for diagnostics whose `AscCode` is uncoded
/// (the common syntax/namespace shapes; see the gap note in
/// `docs/workflow/small-tools.md`).
#[must_use]
pub fn message_code(message: &str) -> Option<i32> {
    if message.starts_with("Syntax error: expecting") {
        Some(1084)
    } else if message.starts_with("Namespace was not found or is not a compile-time constant") {
        Some(1004)
    } else {
        None
    }
}

/// `CompilerHandler` source truncation (`col > 70` keeps `col + 10`
/// chars, long lines keep 70, then `...`).
fn truncate_source(source: &str, col: i32) -> String {
    let total: i32 = i32::try_from(source.chars().count()).unwrap_or(i32::MAX);
    let size = if col > 70 {
        col + 10
    } else if total > 70 {
        70
    } else {
        total
    };
    if size < total {
        let kept: String = source
            .chars()
            .take(usize::try_from(size.max(0)).unwrap_or(0))
            .collect();
        format!("{kept}...")
    } else {
        source.to_string()
    }
}

/// `InputBuffer.getLinePointer(col)`: `col - 1` dots then `^`.
#[must_use]
pub fn line_pointer(col: i32) -> String {
    let dots = usize::try_from((col - 1).max(0)).unwrap_or(0);
    format!("{}^", ".".repeat(dots))
}

/// Standard handler block (blank line, message, optional position
/// and source lines).
pub fn render_standard(row: &DiagRow, err: &mut dyn std::fmt::Write) {
    let _ = writeln!(err);
    match row.code {
        Some(code) => {
            let _ = writeln!(err, "[Compiler] Error #{code}: {}", row.message);
        }
        None => {
            let _ = writeln!(err, "{}", row.message);
        }
    }
    if row.line >= 0 {
        let _ = writeln!(err, "   {}, Ln {}, Col {}: ", row.file, row.line, row.col);
    }
    if !row.source.is_empty() {
        let _ = writeln!(err, "   {}", truncate_source(&row.source, row.col));
        let _ = writeln!(err, "   {}", line_pointer(row.col));
    }
}

/// Sanity handler block (`ERROR:   file = base(ln:col)` …). The
/// reference `mesg` carries `code=…; arg1=…; arg2=…; arg3=…` from
/// `Context.error` (`Context.java:261`); parser syntax errors are
/// formatted with only arg1/arg2 (`expecting X before Y` token
/// names). Rows whose phase did not supply Java arg values render
/// them empty; uncoded rows render the message (documented gap).
pub fn render_sanity(row: &DiagRow, err: &mut dyn std::fmt::Write) {
    let base = row
        .file
        .rsplit('/')
        .next()
        .unwrap_or(&row.file)
        .rsplit('\\')
        .next()
        .unwrap_or(&row.file);
    let mesg = match row.code {
        Some(1084) => match syntax_args(&row.message) {
            Some((before, after)) => format!("code=1084; arg1={before}; arg2={after}"),
            None => format!(
                "code=1084; arg1={}; arg2={}; arg3={}",
                row.arg1, row.arg2, row.arg3
            ),
        },
        Some(code) => format!(
            "code={code}; arg1={}; arg2={}; arg3={}",
            row.arg1, row.arg2, row.arg3
        ),
        None => row.message.clone(),
    };
    let _ = writeln!(err, "ERROR:   file = {base}({}:{})", row.line, row.col);
    let _ = writeln!(err, "         mesg = {mesg}");
    let _ = writeln!(err, "         srce = {}", row.source.trim());
}

/// `expecting <arg1> before <arg2>` token names out of a syntax
/// message (`Syntax error: expecting identifier before assign.`),
/// for the two-argument sanity form. The trailing token name runs
/// to the sentence period (or `end of program` without one).
fn syntax_args(message: &str) -> Option<(String, String)> {
    let rest = message.strip_prefix("Syntax error: expecting ")?;
    let (before, after) = rest.split_once(" before ")?;
    let after = after.strip_suffix('.').unwrap_or(after);
    Some((before.to_string(), after.to_string()))
}

/// Render one diagnostic through the active handler.
pub fn render(row: &DiagRow, sanity: bool, err: &mut dyn std::fmt::Write) {
    if sanity {
        render_sanity(row, err);
    } else {
        render_standard(row, err);
    }
}

/// Coach (`LintEvaluator.logWarnings`) group title for a lint code.
fn coach_title(code: AscCode) -> (i32, &'static str) {
    match code {
        AscCode::NoTypeDecl => (1008, "Missing type declaration."),
        AscCode::AssignmentWithinConditional => (1100, "Assignment within conditional."),
        AscCode::DuplicateArgumentNames => (3584, "Duplicate argument names."),
        AscCode::DuplicateVariableDef => (3596, "Duplicate variable definition."),
        AscCode::BadBoolAssignment => (3591, "Bad Boolean assignment."),
        AscCode::BadNullAssignment => (1103, "Bad null assignment."),
        AscCode::BadNullComparison => (1097, "Bad null comparison."),
        AscCode::BadUndefinedComparison => (1013, "Bad undefined comparison."),
        AscCode::NegativeUintLiteral => (1092, "Negative uint literal."),
        AscCode::MissingNamespaceDecl => (
            1085,
            "Missing namespace declaration (e.g. variable is not defined to be public, private, etc.).",
        ),
        _ => (0, ""),
    }
}

/// Coach report body (`LintEvaluator.logWarnings` `out` buffer),
/// shared by the stderr report and the `_warnings.txt` file.
#[must_use]
pub fn coach_text(rows: &[(AscCode, DiagRow)]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let mut groups: Vec<(AscCode, Vec<&DiagRow>)> = Vec::new();
    for (code, row) in rows {
        match groups.iter_mut().find(|(known, _)| known == code) {
            Some((_, members)) => members.push(row),
            None => groups.push((*code, vec![row])),
        }
    }
    let mut out = String::new();
    out.push_str("\nWarning Report:\n---------------\n\n");
    for (code, members) in &groups {
        let (number, title) = coach_title(*code);
        let _ = writeln!(out, "[Coach] Warning #{number}: {title}");
        out.push_str("-------------------------------------------------------------------------\n");
        for row in members {
            let _ = writeln!(out, "  {}({}): {}", row.file, row.line, row.message);
            let _ = writeln!(out, "    {}", truncate_source(&row.source, row.col));
            let _ = writeln!(out, "    {}", line_pointer(row.col));
        }
        out.push_str(
            "\n-------------------------------------------------------------------------\n\n",
        );
    }
    out
}

/// Print the coach Warning Report for lint diagnostics (grouped by
/// code in first-seen order).
pub fn render_coach(rows: &[(AscCode, DiagRow)], err: &mut dyn std::fmt::Write) {
    if rows.is_empty() {
        return;
    }
    let out = coach_text(rows);
    // `CompilerHandler.warning` framing: blank line, body, newline.
    let _ = writeln!(err);
    let _ = write!(err, "{out}");
    let _ = writeln!(err);
}

/// Whether a resolver diagnostic is a lint warning the coach
/// report owns.
#[must_use]
pub fn is_lint_warning(code: AscCode, severity: Severity) -> bool {
    severity == Severity::Warning && code.is_lint()
}
