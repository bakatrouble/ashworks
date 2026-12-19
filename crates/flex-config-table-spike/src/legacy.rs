//! Legacy Java argv parser over the option table.
//!
//! Grammar reproduced from the current compc path
//! (`normalize_with_flags` + derive-generated clap +
//! `compc/args.rs` error mapping), as measured against
//! `CompcArgs::parse` (see `tests/unit/main.rs`):
//!
//! * one or two dashes are identical for long spellings
//!   (`-output=x` ≡ `--output=x`); a single-dash multi-char token
//!   is always a long (`-oout.swc` is the unknown variable
//!   `oout.swc`, `-j4` is `j4`), and only a lone single char is a
//!   short (`-o`, `-j`);
//! * `+=` append spellings strip to the plain flag (the append
//!   bit is recorded per occurrence for list rows);
//! * `+flexlib`/`+configname` tokens map to the token-group rows;
//!   every other `+token` is recorded as a custom token;
//! * tri-state bools take a value only via `=` (a space value is
//!   a positional); required strings take space or `=`; optional
//!   strings (`0..=1`, no `require_equals`) consume one space
//!   token; `-jobs` needs `=` for a value (bare = `"auto"`);
//! * single-set rows reject a second occurrence under any
//!   spelling; empty `=` values are missing-value errors for
//!   bools and possible-value rows, but accepted strings
//!   elsewhere (`-output=`, `-jobs=`).

use std::collections::HashSet;

use crate::buffer::{ConfigBuffer, ParseError, Source, Value};
use crate::def::{OptionDef, ValueKind};

/// Parse legacy argv (without the program name) over `table`.
pub fn parse_legacy(table: &[OptionDef], argv: &[String]) -> Result<ConfigBuffer, ParseError> {
    let mut buffer = ConfigBuffer::new();
    let mut seen: HashSet<&'static str> = HashSet::new();
    let mut terminated = false;
    let mut i = 0;
    while i < argv.len() {
        let token = &argv[i];
        if terminated {
            buffer.push_positional(token.clone());
            i += 1;
            continue;
        }
        if token == "--" {
            terminated = true;
            i += 1;
            continue;
        }
        if token == "-" {
            buffer.push_positional(token.clone());
            i += 1;
            continue;
        }
        if let Some(rest) = token.strip_prefix('+') {
            i = handle_plus(table, argv, i, rest, &mut buffer, &mut seen)?;
            continue;
        }
        if token.starts_with('-') {
            i = handle_flag(table, argv, i, token, &mut buffer, &mut seen)?;
            continue;
        }
        buffer.push_positional(token.clone());
        i += 1;
    }
    Ok(buffer)
}

/// Split `name[+]=value` into (name without `+`, append, value).
fn split_name_value(body: &str) -> (String, bool, Option<String>) {
    match body.find('=') {
        Some(eq) => {
            let name_part = &body[..eq];
            let append = name_part.ends_with('+');
            (
                name_part.strip_suffix('+').unwrap_or(name_part).to_string(),
                append,
                Some(body[eq + 1..].to_string()),
            )
        }
        None => (body.to_string(), false, None),
    }
}

fn is_flag_like(token: &str) -> bool {
    token.len() > 1 && token.starts_with('-')
}

fn find_long<'t>(table: &'t [OptionDef], name: &str) -> Option<&'t OptionDef> {
    table.iter().find(|def| def.spellings().any(|s| s == name))
}

fn find_short(table: &[OptionDef], short: char) -> Option<&OptionDef> {
    table.iter().find(|def| def.short == Some(short))
}

/// Name used in an unknown-variable error for a token that was
/// expected to be a value (mirrors the oracle: `-output -5`
/// reports unknown `5`, `--output -debug` reports the missing
/// output value instead — see `consume_required`).
fn unknown_name(token: &str) -> String {
    let body = token
        .strip_prefix("--")
        .or_else(|| token.strip_prefix('-'))
        .unwrap_or(token);
    let (name, _, _) = split_name_value(body);
    if let Some(stripped) = name.strip_suffix('+') {
        stripped.to_string()
    } else {
        name
    }
}

fn handle_plus(
    table: &[OptionDef],
    argv: &[String],
    i: usize,
    rest: &str,
    buffer: &mut ConfigBuffer,
    seen: &mut HashSet<&'static str>,
) -> Result<usize, ParseError> {
    let (name, _append, inline) = split_name_value(rest);
    // Only the token-group rows (+flexlib/+configname) are mapped
    // to flags by `normalize`; every other +token is a buffer
    // token (recorded, space value consumed).
    let token_row = table
        .iter()
        .find(|def| def.group == "tokens" && def.spellings().any(|s| s == name));
    if let Some(def) = token_row {
        return occurrence(table, argv, i, def, inline, false, buffer, seen);
    }
    let (value, next) = match inline {
        Some(value) => (value, i + 1),
        None => match argv.get(i + 1) {
            Some(next) if !next.starts_with('-') => (next.clone(), i + 2),
            _ => (String::new(), i + 1),
        },
    };
    buffer.push_custom_token(name, value);
    Ok(next)
}

fn handle_flag(
    table: &[OptionDef],
    argv: &[String],
    i: usize,
    token: &str,
    buffer: &mut ConfigBuffer,
    seen: &mut HashSet<&'static str>,
) -> Result<usize, ParseError> {
    let body = token.strip_prefix("--").unwrap_or_else(|| &token[1..]);
    let (name, append, inline) = split_name_value(body);
    // Lone single char (before any '=') is a short; everything
    // else is a long — the normalize rule (`normalize.rs:145-150`).
    let def = if name.chars().count() == 1 && !token.starts_with("--") {
        let short = name.chars().next().unwrap_or('\0');
        match find_short(table, short) {
            Some(def) => def,
            None => return Err(ParseError::UnknownVariable(name)),
        }
    } else {
        match find_long(table, &name) {
            Some(def) => def,
            None => return Err(ParseError::UnknownVariable(name)),
        }
    };
    occurrence(table, argv, i, def, inline, append, buffer, seen)
}

/// Consume the required space-form value for `def`, or classify
/// the failure the way the oracle does.
fn consume_required(
    table: &[OptionDef],
    argv: &[String],
    i: usize,
    def: &OptionDef,
) -> Result<(String, usize), ParseError> {
    let Some(next) = argv.get(i + 1) else {
        return Err(ParseError::MissingValue(def.report_name().to_string()));
    };
    if is_flag_like(next) {
        if next == "--" || resolves_to_known(table, next) {
            return Err(ParseError::MissingValue(def.report_name().to_string()));
        }
        return Err(ParseError::UnknownVariable(unknown_name(next)));
    }
    Ok((next.clone(), i + 2))
}

fn resolves_to_known(table: &[OptionDef], token: &str) -> bool {
    let body = token.strip_prefix("--").unwrap_or_else(|| &token[1..]);
    let (name, _, _) = split_name_value(body);
    if name.chars().count() == 1 && !token.starts_with("--") {
        find_short(table, name.chars().next().unwrap_or('\0')).is_some()
    } else {
        find_long(table, &name).is_some()
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "one occurrence step needs the table, argv+cursor, and the buffer/seen layer state"
)]
fn occurrence(
    table: &[OptionDef],
    argv: &[String],
    i: usize,
    def: &OptionDef,
    inline: Option<String>,
    append: bool,
    buffer: &mut ConfigBuffer,
    seen: &mut HashSet<&'static str>,
) -> Result<usize, ParseError> {
    if !def.repeatable() && !seen.insert(def.id) {
        return Err(ParseError::Duplicate(def.report_name().to_string()));
    }
    match def.kind {
        ValueKind::TriBool => {
            let value = match inline {
                None => true,
                Some(v) if v.is_empty() => {
                    return Err(ParseError::MissingValue(def.report_name().to_string()));
                }
                Some(v) if v == "true" => true,
                Some(v) if v == "false" => false,
                Some(v) => {
                    return Err(ParseError::InvalidValue {
                        value: v,
                        var: def.report_name().to_string(),
                    });
                }
            };
            buffer.set(def, Value::Bool(value), Source::Cli);
            Ok(i + 1)
        }
        ValueKind::OptionalAutoString => {
            let value = inline.unwrap_or_else(|| def.default_missing.unwrap_or("auto").to_string());
            buffer.set(def, Value::Str(value), Source::Cli);
            Ok(i + 1)
        }
        ValueKind::SingleString => {
            let (value, next, from_inline) = match inline {
                Some(v) => (v, i + 1, true),
                None => {
                    let (v, next) = consume_required(table, argv, i, def)?;
                    (v, next, false)
                }
            };
            if value.is_empty() && from_inline && !def.possible.is_empty() {
                // `-diagnostics-format=`: the oracle maps this to
                // the missing-value line.
                return Err(ParseError::MissingValue(def.report_name().to_string()));
            }
            if !def.possible.is_empty() && !def.possible.contains(&value.as_str()) {
                return Err(ParseError::InvalidValue {
                    value,
                    var: def.report_name().to_string(),
                });
            }
            buffer.set(def, Value::Str(value), Source::Cli);
            Ok(next)
        }
        ValueKind::OptionalString => {
            let (value, next) = match inline {
                Some(v) => (Some(v), i + 1),
                None => match argv.get(i + 1) {
                    Some(next_tok) if !is_flag_like(next_tok) => (Some(next_tok.clone()), i + 2),
                    _ => (None, i + 1),
                },
            };
            match value {
                Some(v) => buffer.set(def, Value::Str(v), Source::Cli),
                None => buffer.set(def, Value::PresentNoValue, Source::Cli),
            }
            Ok(next)
        }
        ValueKind::ListString => {
            let (value, next) = match inline {
                Some(v) => (Some(v), i + 1),
                None => match argv.get(i + 1) {
                    Some(next_tok) if !is_flag_like(next_tok) => (Some(next_tok.clone()), i + 2),
                    _ => (None, i + 1),
                },
            };
            buffer.push_list_occurrence(def, value, append, Source::Cli);
            Ok(next)
        }
    }
}
