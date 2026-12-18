//! Resolver diagnostic classification by emitting phase:
//! unresolved-base rows are dropped (synthesized by
//! `alone::base_family_rows`); unknown-namespace rows (`#1004`)
//! and strict undefined-call rows (`#1180`) go to
//! constant-evaluator buckets (both gated on a clean main
//! phase); everything else is a main-phase body row. Non-strict
//! undefined-name errors are dynamic and dropped.

use std::collections::HashMap;

use asc_frontend::diag::AscCode;
use asc_frontend::semantics::Severity;

use crate::asc::flags::Flags;
use crate::asc::report::{DiagRow, asc_code_number, is_lint_warning, message_code};

/// Resolver diagnostics split by emitting phase.
pub struct Classified {
    /// Non-base, non-namespace errors (main-phase body rows).
    pub errors: Vec<DiagRow>,
    /// `use namespace` unknown-namespace rows (CE phase, `#1004`).
    pub namespaces: Vec<DiagRow>,
    /// Strict undefined-call rows (CE phase, `#1180`).
    pub calls: Vec<DiagRow>,
    pub lint: Vec<(AscCode, DiagRow)>,
}

fn strip_backtick(message: &str, prefix: &str) -> Option<String> {
    let rest = message.strip_prefix(prefix)?;
    let name = rest.strip_suffix('`')?;
    Some(name.to_string())
}

/// Drop the flex-driver ` [at L:C]` trailer the resolver appends
/// to some messages (the asc handler prints position lines
/// separately; Java messages carry no trailer).
fn strip_trailer(message: &str) -> String {
    if let Some(at) = message.rfind(" [at ")
        && message.ends_with(']')
    {
        return message[..at].to_string();
    }
    message.to_string()
}

/// Sanity `arg1` for name-carrying resolver codes: the reference
/// passes the offending name (`Context.error` arg1) for these.
fn name_arg(code: AscCode, message: &str) -> String {
    let clean = strip_trailer(message);
    let extract = |prefix: &str| -> String {
        clean
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix('.'))
            .unwrap_or_default()
            .to_string()
    };
    match code {
        AscCode::UndefinedMethod => extract("Call to a possibly undefined method "),
        AscCode::UnfoundProperty | AscCode::StrictUndefinedProperty => {
            extract("Access of undefined property ")
        }
        AscCode::DuplicateClassDefinition => extract("Duplicate class definition: "),
        AscCode::DuplicateInterfaceDefinition => extract("Duplicate interface definition: "),
        _ => String::new(),
    }
}

#[allow(
    clippy::implicit_hasher,
    reason = "callers pass the resolver text map built with the default hasher"
)]
fn convert_error(
    diag: &asc_frontend::semantics::Diagnostic,
    texts: &HashMap<String, String>,
) -> DiagRow {
    let code = asc_code_number(diag.code).or_else(|| message_code(&diag.message));
    let source = crate::asc::compile::source_line(
        texts.get(&diag.path).map_or("", String::as_str),
        diag.span.line,
    );
    DiagRow::new(
        code,
        strip_trailer(&diag.message),
        &diag.path,
        diag.span,
        &source,
    )
    .with_arg1(&name_arg(diag.code, &diag.message))
}

/// Split resolver diagnostics into phase buckets.
#[must_use]
#[allow(
    clippy::implicit_hasher,
    reason = "callers pass the resolver text map built with the default hasher"
)]
pub fn classify(
    diagnostics: &[asc_frontend::semantics::Diagnostic],
    flags: &Flags,
    texts: &HashMap<String, String>,
) -> Classified {
    let mut errors: Vec<DiagRow> = Vec::new();
    let mut namespaces: Vec<DiagRow> = Vec::new();
    let mut calls: Vec<DiagRow> = Vec::new();
    let mut lint: Vec<(AscCode, DiagRow)> = Vec::new();
    for diag in diagnostics {
        if strip_backtick(&diag.message, "unresolved base/interface `").is_some() {
            continue;
        }
        if diag.severity == Severity::Error {
            if !flags.use_static_semantics
                && matches!(
                    diag.code,
                    AscCode::UnfoundProperty
                        | AscCode::UndefinedMethod
                        | AscCode::StrictUndefinedProperty
                        | AscCode::InaccessibleMethodReference
                )
            {
                continue; // dynamic in the reference's non-strict mode
            }
            let row = convert_error(diag, texts);
            if row.code == Some(1004) {
                namespaces.push(row);
            } else if diag.code == AscCode::UndefinedMethod {
                calls.push(row);
            } else {
                errors.push(row);
            }
        } else if flags.lint_mode && is_lint_warning(diag.code, diag.severity) {
            let code = asc_code_number(diag.code).or_else(|| message_code(&diag.message));
            lint.push((
                diag.code,
                DiagRow::new(
                    code,
                    strip_trailer(&diag.message),
                    &diag.path,
                    diag.span,
                    &crate::asc::compile::source_line(
                        texts.get(&diag.path).map_or("", String::as_str),
                        diag.span.line,
                    ),
                ),
            ));
        }
        // Open-world unresolved-type warnings stay silent here;
        // annotation types are checked against the asc-alone
        // definition set in the CE phase (casts/`new` dynamic).
    }

    Classified {
        errors,
        namespaces,
        calls,
        lint,
    }
}
