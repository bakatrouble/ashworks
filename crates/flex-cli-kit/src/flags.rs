//! Shared flag semantics every kit-based tool agrees on.
//!
//! - `-help` keyword collection (`Mxmlc.processHelp`):
//!   dash-stripped values, de-duplicated in first-seen order,
//!   the empty set becoming `{"help"}`.
//! - The port-only `-jobs[=<n>]` switch value semantics
//!   (shared verbatim by `mxmlc` and `compc` since FLEX-302;
//!   the setting *definition* still lives on each tool's
//!   derive group, this module owns the value rules around
//!   it — the bare-flag `auto` sentinel, the resolved worker
//!   count, and the reference-shaped validation body).

/// Strip leading dashes from a `-help` keyword value.
#[must_use]
pub fn strip_dashes(value: &str) -> &str {
    value.trim_start_matches('-')
}

/// `Mxmlc.processHelp` keyword collection over the raw
/// `-help` values: dash-stripped, de-duplicated in order;
/// empty becomes `["help"]`.
#[must_use]
pub fn help_keywords<I>(values: I) -> Vec<String>
where
    I: IntoIterator<Item = String>,
{
    let mut keywords: Vec<String> = Vec::new();
    for value in values {
        let stripped = strip_dashes(&value).to_string();
        if !keywords.contains(&stripped) {
            keywords.push(stripped);
        }
    }
    if keywords.is_empty() {
        keywords.push("help".to_string());
    }
    keywords
}

/// Parse a boolean flag value (`true`/`false`, case-insensitive);
/// the error text is the CLI-facing shape the hand-rolled
/// parsers (`fontswf`) produce.
pub fn parse_bool_value(option: &str, value: &str) -> Result<bool, String> {
    if value.eq_ignore_ascii_case("true") {
        Ok(true)
    } else if value.eq_ignore_ascii_case("false") {
        Ok(false)
    } else {
        Err(format!("invalid boolean value '{value}' for {option}"))
    }
}

/// Bare-flag sentinel for `-jobs` (`default_missing = "auto"`
/// on the derive fields): resolve to the machine's available
/// parallelism at the point of use.
pub const AUTO_JOBS: &str = "auto";

/// Largest accepted explicit `-jobs` worker count.
pub const MAX_JOBS: i64 = 1024;

/// Reference-shaped validation body for an illegal explicit
/// `-jobs` value (`None` when valid, including the bare-flag
/// `auto` sentinel): the caller wraps it as
/// `command line: Error: variable jobs specifies illegal
/// value '<raw>'`.
#[must_use]
pub fn jobs_error(raw: &str) -> Option<String> {
    if raw == AUTO_JOBS {
        return None;
    }
    let ok = raw
        .trim()
        .parse::<i64>()
        .is_ok_and(|v| (1..=MAX_JOBS).contains(&v));
    if ok {
        None
    } else {
        Some(format!("variable jobs specifies illegal value '{raw}'"))
    }
}

/// Resolve a raw `-jobs` value to a worker count: absent =
/// `1` (the exact serial baseline); bare/`auto` =
/// `available_parallelism`; otherwise the parsed count
/// (validation is `jobs_error`'s job, this stays total).
#[must_use]
pub fn effective_jobs_value(raw: Option<&str>) -> usize {
    match raw {
        None => 1,
        Some(AUTO_JOBS) => match std::thread::available_parallelism() {
            Ok(n) => n.get(),
            Err(_) => 1,
        },
        Some(text) => text.trim().parse::<usize>().unwrap_or(1).max(1),
    }
}
