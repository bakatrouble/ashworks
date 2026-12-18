//! Mini `ConfigurationBuffer` for the `DependencyRootConfiguration`
//! schema (the full `CommandLineConfiguration` tree plus the
//! `dependency.*` vars of `flex2.tools.SwcDependencies`), ported
//! from `ConfigurationBuffer.java` (`setVar`/`clearVar`/
//! `storeValue`/`processValues`) with the schema table in
//! `schema.generated.rs`.

use std::collections::HashMap;

#[path = "schema.generated.rs"]
mod schema;

pub use schema::{AVAILABLE_LOCALES_CSV, CHILD_CONFIGS, SCHEMA};

pub const SOURCE_COMMAND_LINE: &str = "command line";

/// A `ConfigurationException` in tool-facing shape: `source` is
/// the Java `source`/`path` column (`command line`, `defaults`, a
/// config-file path, or `None`), `line` the 1-based locator line
/// or -1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    pub source: Option<String>,
    pub line: i32,
    pub message: String,
}

impl ConfigError {
    #[must_use]
    pub fn new(source: Option<String>, line: i32, message: String) -> Self {
        ConfigError {
            source,
            line,
            message,
        }
    }
    #[must_use]
    pub fn at(source: &str, line: i32, message: String) -> Self {
        ConfigError {
            source: Some(source.to_string()),
            line,
            message,
        }
    }
    #[must_use]
    pub fn command_line(message: String) -> Self {
        ConfigError::at(SOURCE_COMMAND_LINE, -1, message)
    }
    #[must_use]
    pub fn no_source(message: String) -> Self {
        ConfigError {
            source: None,
            line: -1,
            message,
        }
    }
    /// Whether `Mxmlc.processConfigurationException` prints the
    /// `Use 'swcdepends -help' ...` suffix for this error.
    #[must_use]
    pub fn wants_help_suffix(&self) -> bool {
        match &self.source {
            None => true,
            Some(s) => s == SOURCE_COMMAND_LINE,
        }
    }
}

#[must_use]
pub fn unknown_variable(var: &str, source: &str, line: i32) -> ConfigError {
    ConfigError::at(
        source,
        line,
        format!("unknown configuration variable '{var}'"),
    )
}
#[must_use]
pub fn incorrect_count(
    expected: i32,
    passed: usize,
    var: &str,
    source: &str,
    line: i32,
) -> ConfigError {
    ConfigError::at(
        source,
        line,
        format!("configuration variable '{var}' expected {expected} argument(s), got {passed}"),
    )
}

/// One stored configuration value (`ConfigurationValue`).
#[derive(Debug, Clone)]
pub struct Value {
    pub args: Vec<String>,
    pub source: String,
    pub line: i32,
    pub context: Option<String>,
}

/// The configuration buffer: stored values per canonical var,
/// plus the `${token}` table.
#[derive(Debug, Default)]
pub struct Buffer {
    pub values: HashMap<String, Vec<Value>>,
    pub tokens: HashMap<String, String>,
}

impl Buffer {
    #[must_use]
    pub fn with_defaults() -> Self {
        let mut buf = Buffer::default();
        seed_defaults(&mut buf);
        buf
    }

    /// `ConfigurationBuffer.unalias` + `isValidVar`.
    #[must_use]
    pub fn info_for(&self, avar: &str) -> Option<VarInfo> {
        var_info(unalias(avar))
    }

    /// `getVar(var) != null` (after unalias).
    #[must_use]
    pub fn has_var(&self, avar: &str) -> bool {
        self.values.contains_key(unalias(avar))
    }

    /// Stored values for a var (after unalias).
    #[must_use]
    pub fn var_values(&self, avar: &str) -> Option<&Vec<Value>> {
        self.values.get(unalias(avar))
    }

    /// `setVar`: unknown-var and fixed-count checks, then store.
    pub fn set_var(
        &mut self,
        avar: &str,
        args: Vec<String>,
        source: &str,
        line: i32,
        context: Option<String>,
        append: bool,
    ) -> Result<(), ConfigError> {
        let var = unalias(avar);
        let Some(info) = var_info(var) else {
            return Err(unknown_variable(var, source, line));
        };
        if info.arg_count != -1 && args.len() != usize::try_from(info.arg_count).unwrap_or(0) {
            return Err(incorrect_count(
                info.arg_count,
                args.len(),
                var,
                source,
                line,
            ));
        }
        self.store_value(
            var,
            Value {
                args,
                source: source.to_string(),
                line,
                context,
            },
            append,
        )
    }

    fn store_value(&mut self, var: &str, val: Value, append: bool) -> Result<(), ConfigError> {
        let info = var_info(var).unwrap_or(VarInfo {
            name: "",
            arg_count: -1,
            arg_names: &[],
            arg_types: &[],
            flags: 0,
            description: "",
        });
        if let Some(vals) = self.values.get_mut(var) {
            let first_source = vals.first().map_or("", |v| v.source.as_str());
            if !append && first_source != val.source {
                vals.clear();
            } else if !info.allow_multiple() {
                return Err(ConfigError::at(
                    &val.source.clone(),
                    val.line,
                    format!("configuration variable '{var}' must only be set once"),
                ));
            }
            vals.push(val);
        } else {
            self.values.insert(var.to_string(), vec![val]);
        }
        Ok(())
    }

    /// `clearVar`.
    pub fn clear_var(&mut self, avar: &str, source: &str, line: i32) -> Result<(), ConfigError> {
        let var = unalias(avar);
        if var_info(var).is_none() {
            return Err(unknown_variable(var, source, line));
        }
        self.values.remove(var);
        Ok(())
    }

    /// `clearSourceVars`: drop every value from one source
    /// (the CLI re-parse in `Mxmlc.processConfiguration`).
    pub fn clear_source_vars(&mut self, source: &str) {
        for vals in self.values.values_mut() {
            vals.retain(|v| v.source != source);
        }
        self.values.retain(|_, vals| !vals.is_empty());
    }

    /// `setToken` / `getToken` (buffer tokens, then the
    /// system-property fallback).
    pub fn set_token(&mut self, token: &str, value: &str) {
        self.tokens.insert(token.to_string(), value.to_string());
    }
    #[must_use]
    pub fn get_token(&self, token: &str) -> Option<String> {
        match self.tokens.get(token) {
            Some(v) => Some(v.clone()),
            None => flex_config::system_property(token),
        }
    }
    #[must_use]
    pub fn has_token(&self, token: &str) -> bool {
        self.tokens.contains_key(token)
    }

    /// `isChildConfig` (no unalias, `ConfigurationBuffer.java:620`).
    #[must_use]
    pub fn is_child_config(&self, var: &str) -> bool {
        CHILD_CONFIGS.contains(&var)
    }
}

mod commit;
mod file;
mod parse;

mod defaults;
mod varinfo;

use defaults::seed_defaults;

pub use varinfo::{
    FLAG_ADVANCED, FLAG_GREEDY, FLAG_HIDDEN, FLAG_MULTIPLE, FLAG_NOT_DISPLAYED, FLAG_PATH,
    STATIC_ALIASES, VarInfo, leaf_alias, resolve_alias, unalias, var_info, var_infos,
};

pub use commit::{
    Committed, commit_buffer, peek_simple, peek_values, process_values, resolve_virtual_file,
};
pub use file::{excerpt_line, load_config_file};
pub use parse::{NPE_MESSAGE, ParseError};
