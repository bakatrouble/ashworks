//! Method-call usage analysis: the strict-method check.
//!
//! Java counterpart: the `CallExpressionNode` strict arm of
//! `ConstantEvaluator.evaluate` (`modules/asc/src/java/macromedia/asc/
//! semantics/ConstantEvaluator.java`), which logs
//! `kError_Strict_PlainUndefinedMethod` (id 1180, bare calls with no slot)
//! or `kError_Strict_UndefinedMethod` (id 1061, calls through a reference
//! with a known static type) — wordings from `ErrorConstants.java` /
//! `EN/ErrorConstants.xml`. The tree walk that finds call sites lives in
//! `asc-frontend`'s `semantics::Resolver` (it owns the full AST); this
//! module owns the reference wording, the member-table check, the
//! position-trailer encoding (which survives the `flex-compiler-core`
//! adapter's `"; "`-joined, span-dropping error channel), and the
//! `file(line): col:` stderr block renderer consumed by `mxmlc`.

use std::collections::HashSet;

/// `kError_Strict_PlainUndefinedMethod` (id 1180): bare call with no slot.
#[must_use]
pub fn undefined_method_plain(name: &str) -> String {
    format!("Call to a possibly undefined method {name}.")
}

/// `kError_Strict_UndefinedMethod` (id 1061): call through a reference
/// with a known static type.
#[must_use]
pub fn undefined_method_through(name: &str, static_type: &str) -> String {
    format!(
        "Call to a possibly undefined method {name} through a reference with static type {static_type}."
    )
}

/// Known member names of one static type (methods + fields — a `var f:
/// Function` field is callable, so fields count, as in Java slot lookup).
#[derive(Debug, Clone, Default)]
pub struct MethodTable {
    type_name: String,
    members: HashSet<String>,
}

impl MethodTable {
    pub fn new(type_name: &str, members: impl IntoIterator<Item = String>) -> Self {
        MethodTable {
            type_name: type_name.to_string(),
            members: members.into_iter().collect(),
        }
    }

    #[must_use]
    pub fn type_name(&self) -> &str {
        &self.type_name
    }

    #[must_use]
    pub fn defines(&self, method: &str) -> bool {
        self.members.contains(method)
    }

    /// The `kError_Strict_UndefinedMethod` verdict: `None` when the call is
    /// safe (method defined), the exact reference error otherwise.
    #[must_use]
    pub fn check_call(&self, method: &str) -> Option<String> {
        if self.defines(method) {
            None
        } else {
            Some(undefined_method_through(method, &self.type_name))
        }
    }
}

/// Position trailer appended to method-error messages by `asc-frontend`:
/// the `flex-compiler-core` adapters join diagnostics with `"; "` and drop
/// spans, so `(line, column)` rides in the message. The trailer contains no
/// `"; "` and sits at the very end, so joining never corrupts it.
#[must_use]
pub fn position_trailer(line: u32, column: u32) -> String {
    format!(" [at {line}:{column}]")
}

/// Split a method-error message into display text + position. Returns
/// `None` when the message carries no trailer (not a positioned
/// method error).
#[must_use]
pub fn parse_trailer(message: &str) -> Option<(String, u32, u32)> {
    let (head, tail) = message.rsplit_once(" [at ")?;
    let tail = tail.strip_suffix(']')?;
    let (line, column) = tail.split_once(':')?;
    Some((head.to_string(), line.parse().ok()?, column.parse().ok()?))
}

/// Reference `Definition` display: `pkg.Name` → `pkg:Name` (the flex2
/// QName fold); wildcard (`pkg.*` → `pkg`) and undotted paths pass
/// through.
#[must_use]
pub fn definition_name(path: &str) -> String {
    if let Some(package) = path.strip_suffix(".*") {
        // Wildcard import errors name the package, not the `.*`
        // (`Definition flash.bogus could not be found.`).
        return package.to_string();
    }
    match path.rsplit_once('.') {
        Some((pkg, name)) => format!("{pkg}:{name}"),
        None => path.to_string(),
    }
}

/// One reference stderr block:
///
/// ```text
/// {target}({line}): col: {col} Error: {msg}
///
/// {excerpt}
/// {caret}
/// ```
///
/// `excerpt` is the verbatim source line; `caret` is `col - 1` spaces plus
/// `^` under the offending name. Blocks are joined with a blank line by
/// the caller (no trailing blank), matching the `mxmlc` output.
#[must_use]
pub fn render_block(target: &str, line: u32, column: u32, msg: &str, excerpt: &str) -> String {
    let caret = format!("{}^", " ".repeat(column.saturating_sub(1) as usize));
    format!("{target}({line}): col: {column} Error: {msg}\n\n{excerpt}\n{caret}")
}
