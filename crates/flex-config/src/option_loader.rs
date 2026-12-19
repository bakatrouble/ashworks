// SPDX-License-Identifier: LGPL-3.0-or-later
//! Interpreters over [`OptionDef`] rows (FLEX-310 phase 1):
//! the flat-TOML loader, the env layer, and buffer merge.
//! Productionised from the `flex-config-table-spike` prototype
//! (`toml_env.rs`/`buffer.rs`) with the full production kind
//! set; semantics match the generated serde/env/merge glue
//! they will incrementally replace (unknown TOML keys are
//! collected into the returned report instead of being silently
//! ignored by serde, per the prototype/spec decision).
//!
//! The buffer stays deliberately small: one tracked value per
//! option id plus per-occurrence `append` flags for list rows
//! (the locale fold consumes exactly that shape today via a
//! hand scan).

use std::collections::HashMap;

use crate::option_def::{Merge, OptionDef, ValueKind};

/// Which layer set a value. Precedence order is declaration
/// order: `Default < File < Toml < Env < Cli` (the crate's
/// resolution order, `docs/workflow/config-crate.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// Baked-in defaults.
    Default,
    /// `flex-config.xml` file layer.
    File,
    /// Flat `flex.toml` layer.
    Toml,
    /// Environment layer.
    Env,
    /// Command line.
    Cli,
}

/// One resolved value (or a present-with-no-value occurrence,
/// which `Option<String>` fields collapse to `None` but the
/// buffer keeps distinct from "absent").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Str(String),
    List(Vec<String>),
    /// Occurrence present with no value (bare `0..=1` string
    /// toggles in compc: `-strict`, `-benchmark`).
    PresentNoValue,
}

impl Value {
    /// The string view used by typed read layers, if any.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
}

/// A value plus its layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackedValue {
    pub value: Value,
    pub layer: Layer,
}

/// Tracked values keyed by option id, plus per-occurrence
/// `append` flags for list rows.
#[derive(Debug, Default)]
pub struct ConfigBuffer {
    values: HashMap<&'static str, TrackedValue>,
    append_occurrences: HashMap<&'static str, Vec<bool>>,
}

impl ConfigBuffer {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The tracked value for one option id, if set by any layer.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&TrackedValue> {
        self.values.get(id)
    }

    /// Whether the option occurred at all (including a
    /// present-with-no-value occurrence).
    #[must_use]
    pub fn is_present(&self, id: &str) -> bool {
        self.values.contains_key(id)
    }

    /// Per-occurrence `append` flags for a list row, in order.
    #[must_use]
    pub fn append_occurrences(&self, id: &str) -> &[bool] {
        self.append_occurrences.get(id).map_or(&[], Vec::as_slice)
    }

    /// Set one scalar/bool/string occurrence (layer application
    /// replaces; within-layer duplicate rejection is the argv
    /// front end's job).
    pub fn set(&mut self, def: &OptionDef, value: Value, layer: Layer) {
        self.values.insert(def.id, TrackedValue { value, layer });
    }

    /// Append one occurrence to a list row, recording its
    /// `append` flag. `None` = bare occurrence (records the
    /// flag, appends nothing — compc's bare `-load-config`).
    pub fn push_list_occurrence(
        &mut self,
        def: &OptionDef,
        value: Option<String>,
        append: bool,
        layer: Layer,
    ) {
        self.append_occurrences
            .entry(def.id)
            .or_default()
            .push(append);
        let entry = self.values.entry(def.id).or_insert_with(|| TrackedValue {
            value: Value::List(Vec::new()),
            layer,
        });
        entry.layer = layer;
        if let Value::List(list) = &mut entry.value
            && let Some(value) = value
        {
            list.push(value);
        }
    }

    /// Layer `upper` over `self` with each row's merge rule.
    pub fn apply_layer(&mut self, upper: &ConfigBuffer, table: &[OptionDef]) {
        for def in table {
            let Some(incoming) = upper.get(def.id) else {
                continue;
            };
            match def.merge {
                Merge::ReplaceScalar => {
                    self.set(def, incoming.value.clone(), incoming.layer);
                }
                Merge::OrBool => {
                    let current = matches!(
                        self.get(def.id).map(|tracked| &tracked.value),
                        Some(Value::Bool(true))
                    );
                    let next = matches!(incoming.value, Value::Bool(true));
                    self.set(def, Value::Bool(current || next), incoming.layer);
                }
                Merge::ConcatList | Merge::UnionList => {
                    let merged = match (
                        self.get(def.id).map(|tracked| &tracked.value),
                        &incoming.value,
                    ) {
                        (Some(Value::List(list)), Value::List(extra)) => {
                            let mut merged = list.clone();
                            if def.merge == Merge::UnionList {
                                for item in extra {
                                    if !merged.contains(item) {
                                        merged.push(item.clone());
                                    }
                                }
                            } else {
                                merged.extend(extra.iter().cloned());
                            }
                            merged
                        }
                        (_, Value::List(extra)) => extra.clone(),
                        _ => Vec::new(),
                    };
                    self.set(def, Value::List(merged), incoming.layer);
                }
                Merge::ReplaceListWhenNonEmpty => {
                    let replace = match &incoming.value {
                        Value::List(list) => !list.is_empty(),
                        _ => true,
                    };
                    if replace {
                        self.set(def, incoming.value.clone(), incoming.layer);
                    }
                }
            }
        }
    }
}

/// Load a flat TOML document into a fresh buffer at the
/// [`Layer::Toml`] layer. Unknown keys are collected into the
/// returned report (the generated serde impl ignores them
/// silently; surfacing them lets callers warn, the `convert`
/// module's warn-and-omit precedent).
///
/// # Errors
/// TOML syntax errors and per-kind type mismatches (including
/// `possible`-value violations) return the message Java-shaped
/// where the generated code has a shape to match.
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
            ValueKind::FlagBool | ValueKind::TriBool => {
                let Some(b) = value.as_bool() else {
                    return Err(format!("toml key '{key}' must be a boolean"));
                };
                buffer.set(def, Value::Bool(b), Layer::Toml);
            }
            ValueKind::SingleString
            | ValueKind::SinglePath
            | ValueKind::OptionalString
            | ValueKind::OptionalAutoString => {
                let Some(s) = value.as_str() else {
                    return Err(format!("toml key '{key}' must be a string"));
                };
                if !def.possible.is_empty() && !def.possible.contains(&s) {
                    return Err(format!(
                        "invalid value '{s}' for configuration variable '{}'",
                        def.report_name()
                    ));
                }
                buffer.set(def, Value::Str(s.to_string()), Layer::Toml);
            }
            ValueKind::ListString | ValueKind::PairString => {
                let Some(items) = value.as_array() else {
                    return Err(format!("toml key '{key}' must be an array of strings"));
                };
                for item in items {
                    let Some(s) = item.as_str() else {
                        return Err(format!("toml key '{key}' must be an array of strings"));
                    };
                    buffer.push_list_occurrence(def, Some(s.to_string()), false, Layer::Toml);
                }
                if items.is_empty() {
                    // Record presence with an empty list so layer
                    // application can tell "set to empty" from
                    // "absent" (replace-when-non-empty rows rely
                    // on the distinction).
                    buffer.set(def, Value::List(Vec::new()), Layer::Toml);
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
                Layer::Env,
            );
        }
    }
}
