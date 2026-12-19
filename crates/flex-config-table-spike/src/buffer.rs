//! The single landing zone every front end writes into: one
//! tracked value per option id (Java's `ConfigurationBuffer`
//! design, which `flex-config`'s `Tracked<T>`/`Source` already
//! mirrors for its covered subset — here generalised to a
//! `Value` enum and to the TOML/env layers).

use std::collections::HashMap;

use crate::def::OptionDef;

/// Which layer set a value. Precedence order is declaration
/// order: `Default < File < Toml < Env < Cli`
/// (`docs/workflow/config-crate.md`, "Precedence").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Default,
    File,
    Toml,
    Env,
    Cli,
}

/// One resolved value (or a present-with-no-value occurrence,
/// which the current `Option<String>` fields collapse to `None`
/// but the buffer must keep distinct from "absent" to reproduce
/// single-set duplicate errors and the locale fold).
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
    /// The string view used by the typed read layer, if any.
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
    pub source: Source,
}

/// Structured parse failure. The current compc path renders
/// clap errors to text and scrapes the text back into
/// Java-shaped lines (`crates/flex-compiler/src/compc/args.rs:242-353`);
/// the table parser produces the classification directly and the
/// caller renders it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// `unknown configuration variable '<name>'` (name as given).
    UnknownVariable(String),
    /// `configuration variable '<var>' must only be set once`.
    Duplicate(String),
    /// `configuration variable '<var>' expected 1 argument(s), got 0`.
    MissingValue(String),
    /// `invalid value '<value>' for configuration variable '<var>'`.
    InvalidValue { value: String, var: String },
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::UnknownVariable(name) => {
                write!(f, "unknown configuration variable '{name}'")
            }
            ParseError::Duplicate(var) => {
                write!(f, "configuration variable '{var}' must only be set once")
            }
            ParseError::MissingValue(var) => {
                write!(
                    f,
                    "configuration variable '{var}' expected 1 argument(s), got 0"
                )
            }
            ParseError::InvalidValue { value, var } => {
                write!(
                    f,
                    "invalid value '{value}' for configuration variable '{var}'"
                )
            }
        }
    }
}

impl std::error::Error for ParseError {}

/// Tracked values keyed by option id, plus the argv leftovers
/// (positionals and custom `+token`s) the current parsers carry
/// as `file_specs`/token context.
#[derive(Debug, Default)]
pub struct ConfigBuffer {
    values: HashMap<&'static str, TrackedValue>,
    /// Per-occurrence `append` flags (`+=` spellings), in argv
    /// order, for list rows. The locale fold consumes exactly
    /// this shape today via a hand scan (`scan_locale_occurrences`);
    /// the table parser records it for every list row for free.
    append_occurrences: HashMap<&'static str, Vec<bool>>,
    positionals: Vec<String>,
    custom_tokens: Vec<(String, String)>,
}

impl ConfigBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// The tracked value for one option id, if set by any layer.
    pub fn get(&self, id: &str) -> Option<&TrackedValue> {
        self.values.get(id)
    }

    /// Whether the option occurred at all (including a
    /// present-with-no-value occurrence).
    pub fn is_present(&self, id: &str) -> bool {
        self.values.contains_key(id)
    }

    pub fn positionals(&self) -> &[String] {
        &self.positionals
    }

    pub fn custom_tokens(&self) -> &[(String, String)] {
        &self.custom_tokens
    }

    pub fn append_occurrences(&self, id: &str) -> &[bool] {
        self.append_occurrences.get(id).map_or(&[], Vec::as_slice)
    }

    /// Record a positional token (bare word, or anything after
    /// `--`).
    pub fn push_positional(&mut self, token: String) {
        self.positionals.push(token);
    }

    /// Record a custom `+name=value` token the table does not
    /// own (Java's buffer tokens feed `${...}` expansion).
    pub fn push_custom_token(&mut self, name: String, value: String) {
        self.custom_tokens.push((name, value));
    }

    /// Set one scalar/bool/string occurrence. Duplicate
    /// detection is the caller's job for the argv front end
    /// (it must reject within one layer); layer application
    /// (`apply_layer`) replaces instead.
    pub fn set(&mut self, def: &OptionDef, value: Value, source: Source) {
        self.values.insert(def.id, TrackedValue { value, source });
    }

    /// Append one occurrence to a list row, recording its
    /// `append` flag. `None` value = bare occurrence (records
    /// the flag, appends nothing — compc's bare `-load-config`
    /// shape).
    pub fn push_list_occurrence(
        &mut self,
        def: &OptionDef,
        value: Option<String>,
        append: bool,
        source: Source,
    ) {
        self.append_occurrences
            .entry(def.id)
            .or_default()
            .push(append);
        let entry = self.values.entry(def.id).or_insert_with(|| TrackedValue {
            value: Value::List(Vec::new()),
            source,
        });
        entry.source = source;
        if let Value::List(list) = &mut entry.value
            && let Some(value) = value
        {
            list.push(value);
        }
    }

    /// Layer `upper` over `self` with each row's merge rule:
    /// scalars/bools replace when present, lists concat
    /// (`ConcatList`), union with dedup (`UnionList`), replace
    /// when non-empty (`ReplaceListWhenNonEmpty`).
    pub fn apply_layer(&mut self, upper: &ConfigBuffer, table: &[OptionDef]) {
        for def in table {
            let Some(incoming) = upper.get(def.id) else {
                continue;
            };
            match def.merge {
                crate::def::Merge::ReplaceScalar | crate::def::Merge::ReplaceWhenSet => {
                    self.set(def, incoming.value.clone(), incoming.source);
                }
                crate::def::Merge::ConcatList => match (&self.get(def.id), &incoming.value) {
                    (Some(current), Value::List(extra)) => {
                        let mut merged = match &current.value {
                            Value::List(list) => list.clone(),
                            _ => Vec::new(),
                        };
                        merged.extend(extra.iter().cloned());
                        self.set(def, Value::List(merged), incoming.source);
                    }
                    _ => {
                        self.set(def, incoming.value.clone(), incoming.source);
                    }
                },
                crate::def::Merge::UnionList => match (&self.get(def.id), &incoming.value) {
                    (Some(current), Value::List(extra)) => {
                        let mut merged = match &current.value {
                            Value::List(list) => list.clone(),
                            _ => Vec::new(),
                        };
                        for item in extra {
                            if !merged.contains(item) {
                                merged.push(item.clone());
                            }
                        }
                        self.set(def, Value::List(merged), incoming.source);
                    }
                    _ => {
                        self.set(def, incoming.value.clone(), incoming.source);
                    }
                },
                crate::def::Merge::ReplaceListWhenNonEmpty => {
                    let replace = match &incoming.value {
                        Value::List(list) => !list.is_empty(),
                        _ => true,
                    };
                    if replace {
                        self.set(def, incoming.value.clone(), incoming.source);
                    }
                }
            }
        }
        self.positionals.extend(upper.positionals.iter().cloned());
        self.custom_tokens
            .extend(upper.custom_tokens.iter().cloned());
    }
}
