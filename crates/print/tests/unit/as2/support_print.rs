// SPDX-License-Identifier: Apache-2.0
//! Print-side round-trip helpers for the AS2 printer
//! tests (split from `support` for the layout limit):
//! parse-print-reparse checks over `support` fixtures.

use ash_print::as2::{PrintOptions, print_document_with_trivia};

use super::support::{parse_with_trivia, zero_spans};

fn debug_diff(left: &str, right: &str) -> String {
    let at = left
        .bytes()
        .zip(right.bytes())
        .position(|(a, b)| a != b)
        .unwrap_or(left.len().min(right.len()));
    let lo = at.saturating_sub(200);
    let hi = (at + 300).min(left.len());
    let hi_r = (at + 300).min(right.len());
    format!(
        "first debug diff at byte {at}\n--- original ---\n{}\n--- reparsed ---\n{}",
        &left[lo..hi],
        &right[lo..hi_r]
    )
}

/// Print `src` (which must parse) with trivia under `options`.
#[must_use]
pub fn print_with(src: &str, options: &PrintOptions) -> String {
    let (document, trivia) =
        parse_with_trivia(src).unwrap_or_else(|e| panic!("fixture does not parse: {e}\n{src}"));
    print_document_with_trivia(&document, &trivia, options)
}

/// Print `src` under the default options.
#[must_use]
pub fn print_default(src: &str) -> String {
    print_with(src, &PrintOptions::default())
}

/// The round-trip + idempotence check. `Ok(printed)` on success,
/// `Err(report)` describing the first break on failure.
pub fn check(src: &str, options: &PrintOptions) -> Result<String, String> {
    let (mut document, trivia) =
        parse_with_trivia(src).map_err(|e| format!("parse refused: {e}"))?;
    let printed = print_document_with_trivia(&document, &trivia, options);
    let (mut reparsed, retrivia) = parse_with_trivia(&printed)
        .map_err(|e| format!("reparse refused: {e}\n--- printed ---\n{printed}"))?;
    zero_spans(&mut document);
    zero_spans(&mut reparsed);
    if document.statements != reparsed.statements {
        return Err(format!(
            "shape differs\n--- source ---\n{src}\n--- printed ---\n{printed}\n{}",
            debug_diff(
                &format!("{:?}", document.statements),
                &format!("{:?}", reparsed.statements)
            )
        ));
    }
    let reprinted = print_document_with_trivia(&reparsed, &retrivia, options);
    if reprinted != printed {
        return Err(format!(
            "not idempotent\n--- source ---\n{src}\n--- printed ---\n{printed}\n--- reprinted ---\n{reprinted}"
        ));
    }
    Ok(printed)
}

/// Assert the full round-trip + idempotence property for `src`.
pub fn assert_roundtrip(src: &str) {
    if let Err(report) = check(src, &PrintOptions::default()) {
        panic!("round-trip failed:\n{report}");
    }
}

/// Assert the property under non-default options.
pub fn assert_roundtrip_with(src: &str, options: &PrintOptions) {
    if let Err(report) = check(src, options) {
        panic!("round-trip failed:\n{report}");
    }
}

/// Assert the exact printed text under the default options.
pub fn assert_prints(src: &str, expected: &str) {
    assert_eq!(print_default(src), expected, "source:\n{src}");
}
