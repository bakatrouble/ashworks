//! Shared value decoding/validation for both directions (the
//! converter's `values.rs`/`parse.rs` wordings, value-level).
//! `var` is always the canonical configuration-variable name.

use super::{ConversionError, decode_int, err, raw_of, requires_bool, requires_int};

/// Bool from a TOML bool or a `'true'`/`'false'` string.
pub(super) fn bool_value(var: &str, value: &toml::Value) -> Result<bool, ConversionError> {
    match value {
        toml::Value::Boolean(flag) => Ok(*flag),
        toml::Value::String(text) if text == "true" => Ok(true),
        toml::Value::String(text) if text == "false" => Ok(false),
        other => Err(requires_bool(var, &raw_of(other))),
    }
}

/// Non-empty string (project schema rejects empty scalar values).
pub(super) fn str_value(var: &str, value: &toml::Value) -> Result<String, ConversionError> {
    match value {
        toml::Value::String(text) if !text.is_empty() => Ok(text.clone()),
        toml::Value::String(_) => Err(err(format!(
            "configuration variable '{var}' must not be empty"
        ))),
        other => Err(err(format!(
            "configuration variable '{var}' requires a string, got '{}'",
            raw_of(other)
        ))),
    }
}

/// Array of strings; empty (whitespace-only) entries are errors,
/// mirroring the project schema's non-empty-list validation.
pub(super) fn string_list(var: &str, value: &toml::Value) -> Result<Vec<String>, ConversionError> {
    let toml::Value::Array(items) = value else {
        return Err(err(format!(
            "configuration variable '{var}' requires a list of strings, got '{}'",
            raw_of(value)
        )));
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let toml::Value::String(text) = item else {
            return Err(err(format!(
                "configuration variable '{var}' requires a list of strings, got '{}'",
                raw_of(item)
            )));
        };
        if text.trim().is_empty() {
            return Err(err(format!(
                "configuration variable '{var}' entries must not be empty"
            )));
        }
        out.push(text.clone());
    }
    Ok(out)
}

/// Validate `a,b` pair strings (`compiler.define` name/value and
/// `compiler.namespaces.namespace` uri/manifest): exactly one
/// comma, both sides non-empty (the converter's `check_no_comma`
/// over both parts).
pub(super) fn validate_pairs(var: &str, entries: &[String]) -> Result<(), ConversionError> {
    let (_, second, requires) = if var == "compiler.define" {
        ("name", "value", "non-empty name and value")
    } else {
        ("uri", "manifest", "non-empty uri and manifest")
    };
    for entry in entries {
        let Some((head, tail)) = entry.split_once(',') else {
            return Err(err(format!(
                "configuration variable '{var}' requires {requires}"
            )));
        };
        if head.is_empty() || tail.is_empty() {
            return Err(err(format!(
                "configuration variable '{var}' requires {requires}"
            )));
        }
        if tail.contains(',') {
            return Err(err(format!(
                "configuration variable '{var}' {second} '{tail}' must not contain commas"
            )));
        }
    }
    Ok(())
}

/// Validate `swc,url[,failover]` strings: at least two non-empty
/// comma-separated parts.
pub(super) fn validate_rsl(entries: &[String]) -> Result<(), ConversionError> {
    for entry in entries {
        let parts: Vec<&str> = entry.split(',').collect();
        if parts.len() < 2 || parts.iter().any(|part| part.is_empty()) {
            return Err(err(format!(
                "configuration variable 'runtime-shared-library-path' requires \
                 'swc,rsl-url[,failover]', got '{entry}'"
            )));
        }
    }
    Ok(())
}

/// Integer from a TOML integer or a Java-decodable string.
pub(super) fn int_value(var: &str, value: &toml::Value) -> Result<i128, ConversionError> {
    match value {
        toml::Value::Integer(number) => Ok(i128::from(*number)),
        toml::Value::String(text) => decode_int(text).ok_or_else(|| requires_int(var, text)),
        other => Err(requires_int(var, &raw_of(other))),
    }
}

/// `u32` integer (flat string form accepted, range-checked).
pub(super) fn uint_value(var: &str, value: &toml::Value) -> Result<u32, ConversionError> {
    let raw = int_value(var, value)?;
    u32::try_from(raw).map_err(|_| requires_int(var, &raw_of(value)))
}

/// `i64` integer (flat string form accepted, range-checked).
pub(super) fn int64_value(var: &str, value: &toml::Value) -> Result<i64, ConversionError> {
    let raw = int_value(var, value)?;
    i64::try_from(raw).map_err(|_| requires_int(var, &raw_of(value)))
}

/// Flat pair tokens (`["800", "600"]` or the comma form
/// `["800,600"]`) to exactly two integers.
pub(super) fn pair_flat(var: &str, value: &toml::Value) -> Result<[i64; 2], ConversionError> {
    let toml::Value::Array(items) = value else {
        return Err(err(format!(
            "configuration variable '{var}' requires a list of strings, got '{}'",
            raw_of(value)
        )));
    };
    let mut tokens: Vec<String> = Vec::new();
    for item in items {
        match item {
            toml::Value::String(text) => {
                tokens.extend(text.split(',').map(str::to_string));
            }
            toml::Value::Integer(number) => tokens.push(number.to_string()),
            other => return Err(requires_int(var, &raw_of(other))),
        }
    }
    tokens_to_pair(var, &tokens)
}

/// Project pair (`[width, height]` integers) to exactly two
/// integers; numeric strings are accepted leniently.
pub(super) fn pair_project(
    var: &str,
    hint: &str,
    value: &toml::Value,
) -> Result<[i64; 2], ConversionError> {
    let toml::Value::Array(items) = value else {
        return Err(err(format!(
            "configuration variable '{var}' must be {hint}"
        )));
    };
    if items.len() != 2 {
        return Err(err(format!(
            "configuration variable '{var}' must be {hint}"
        )));
    }
    let mut tokens = Vec::with_capacity(2);
    for item in items {
        tokens.push(match item {
            toml::Value::Integer(number) => number.to_string(),
            toml::Value::String(text) => text.clone(),
            other => return Err(requires_int(var, &raw_of(other))),
        });
    }
    tokens_to_pair(var, &tokens)
}

fn tokens_to_pair(var: &str, tokens: &[String]) -> Result<[i64; 2], ConversionError> {
    if tokens.len() != 2 {
        return Err(err(format!(
            "configuration variable '{var}' must name exactly two integers, got '{}'",
            tokens.join(",")
        )));
    }
    let mut pair = [0i64; 2];
    for (slot, token) in pair.iter_mut().zip(tokens) {
        let decoded = decode_int(token).ok_or_else(|| requires_int(var, token))?;
        *slot = i64::try_from(decoded).map_err(|_| requires_int(var, token))?;
    }
    Ok(pair)
}

/// `jobs` from a string or integer (both document forms accept
/// either; the project schema keeps the verbatim scalar).
pub(super) fn jobs_value(var: &str, value: &toml::Value) -> Result<String, ConversionError> {
    match value {
        toml::Value::String(text) => Ok(text.clone()),
        toml::Value::Integer(number) => Ok(number.to_string()),
        other => Err(err(format!(
            "configuration variable '{var}' requires an integer or a string, got '{}'",
            raw_of(other)
        ))),
    }
}

fn is_invalid_frame_piece(text: &str) -> bool {
    text.is_empty() || text.chars().any(|c| c == ',' || c.is_whitespace())
}

/// Flat `label,classname...` strings to project frame tables.
pub(super) fn frames_flat(value: &toml::Value) -> Result<Vec<toml::Value>, ConversionError> {
    let var = "frames.frame";
    let entries = string_list(var, value)?;
    let mut out = Vec::with_capacity(entries.len());
    for entry in &entries {
        let mut parts = entry.split(',');
        let label = parts.next().unwrap_or_default();
        let classes: Vec<&str> = parts.collect();
        if is_invalid_frame_piece(label) {
            return Err(err(format!(
                "'{var}' label '{label}' must be non-empty without commas or whitespace"
            )));
        }
        if classes.is_empty() {
            return Err(err(format!(
                "configuration variable '{var}' expected at least 2 argument(s) \
                 (label, classname...), got 1"
            )));
        }
        for class in &classes {
            if is_invalid_frame_piece(class) {
                return Err(err(format!(
                    "'{var}' class names must be non-empty without commas or whitespace"
                )));
            }
        }
        let mut frame = toml::Table::new();
        frame.insert("label".to_string(), toml::Value::String(label.to_string()));
        frame.insert(
            "classes".to_string(),
            toml::Value::Array(
                classes
                    .iter()
                    .map(|c| toml::Value::String((*c).to_string()))
                    .collect(),
            ),
        );
        out.push(toml::Value::Table(frame));
    }
    Ok(out)
}

/// Project frame tables to flat `label,classname...` strings.
pub(super) fn frames_project(
    value: &toml::Value,
    warnings: &mut Vec<String>,
) -> Result<Vec<String>, ConversionError> {
    let var = "frames.frame";
    let toml::Value::Array(frames) = value else {
        return Err(err(format!(
            "configuration variable '{var}' requires a list of frames, got '{}'",
            raw_of(value)
        )));
    };
    let mut out = Vec::with_capacity(frames.len());
    for frame in frames {
        let toml::Value::Table(table) = frame else {
            return Err(err(format!(
                "configuration variable '{var}' requires frame tables, got '{}'",
                raw_of(frame)
            )));
        };
        for key in table.keys() {
            if key != "label" && key != "classes" {
                warnings.push(super::unsupported(
                    &format!("frames.frame.{key}"),
                    "flat TOML",
                ));
            }
        }
        let label = table
            .get("label")
            .map(|v| str_value(var, v))
            .transpose()?
            .unwrap_or_default();
        if is_invalid_frame_piece(&label) {
            return Err(err(format!(
                "'{var}' label '{label}' must be non-empty without commas or whitespace"
            )));
        }
        let classes = match table.get("classes") {
            Some(classes) => string_list(var, classes)?,
            None => Vec::new(),
        };
        if classes.is_empty() {
            return Err(err(format!(
                "configuration variable '{var}' entry '{label}' must name at least one class"
            )));
        }
        for class in &classes {
            if is_invalid_frame_piece(class) {
                return Err(err(format!(
                    "'{var}' class names must be non-empty without commas or whitespace"
                )));
            }
        }
        let mut joined = label;
        for class in classes {
            joined.push(',');
            joined.push_str(&class);
        }
        out.push(joined);
    }
    Ok(out)
}
