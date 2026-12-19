//! Flat-TOML and env layer loaders over the table — the two
//! surfaces the derive generates as serde impls and env glue
//! (`serde_gen.rs`, `glue_gen.rs:66-85`). Semantics matched to
//! the current generated code: unknown TOML keys are ignored
//! (collected into the returned report), missing keys default,
//! list rows take string arrays, tri-state bools take booleans,
//! `possible` rows validate their value.

use crate::buffer::{ConfigBuffer, Source, Value};
use crate::def::{OptionDef, ValueKind};

/// Load a flat TOML document into a fresh buffer at the
/// [`Source::Toml`] layer. Returns the buffer plus the unknown
/// keys seen (the generated serde impl ignores them silently;
/// the table loader surfaces them so callers can warn — the
/// `convert` module's warn-and-omit precedent).
pub fn load_toml(table: &[OptionDef], text: &str) -> Result<(ConfigBuffer, Vec<String>), String> {
    let doc: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let mut buffer = ConfigBuffer::new();
    let mut unknown = Vec::new();
    for (key, value) in &doc {
        let Some(def) = table.iter().find(|d| !d.skip && d.toml == key) else {
            unknown.push(key.clone());
            continue;
        };
        match def.kind {
            ValueKind::TriBool => {
                let Some(b) = value.as_bool() else {
                    return Err(format!("toml key '{key}' must be a boolean"));
                };
                buffer.set(def, Value::Bool(b), Source::Toml);
            }
            ValueKind::SingleString | ValueKind::OptionalString | ValueKind::OptionalAutoString => {
                let Some(s) = value.as_str() else {
                    return Err(format!("toml key '{key}' must be a string"));
                };
                if !def.possible.is_empty() && !def.possible.contains(&s) {
                    return Err(format!(
                        "invalid value '{s}' for configuration variable '{}'",
                        def.report_name()
                    ));
                }
                buffer.set(def, Value::Str(s.to_string()), Source::Toml);
            }
            ValueKind::ListString => {
                let Some(items) = value.as_array() else {
                    return Err(format!("toml key '{key}' must be an array of strings"));
                };
                for item in items {
                    let Some(s) = item.as_str() else {
                        return Err(format!("toml key '{key}' must be an array of strings"));
                    };
                    buffer.push_list_occurrence(def, Some(s.to_string()), false, Source::Toml);
                }
                if items.is_empty() {
                    // Record presence with an empty list so layer
                    // application can tell "set to empty" from
                    // "absent" (replace-when-non-empty rows rely
                    // on the distinction).
                    buffer.set(def, Value::List(Vec::new()), Source::Toml);
                }
            }
        }
    }
    Ok((buffer, unknown))
}

/// Apply the env layer onto `buffer` in place (each row with an
/// `env` name reads through `get`, appends its `env_suffix`).
/// Only `flexlib`/`FLEX_HOME` carries env metadata today.
pub fn apply_env(
    table: &[OptionDef],
    buffer: &mut ConfigBuffer,
    get: &dyn Fn(&str) -> Option<String>,
) {
    for def in table {
        let Some(env) = def.env else { continue };
        if let Some(value) = get(env) {
            buffer.set(
                def,
                Value::Str(format!("{value}{}", def.env_suffix)),
                Source::Env,
            );
        }
    }
}
