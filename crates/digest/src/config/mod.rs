//! Mini `ConfigurationBuffer` + `CommandLineConfigurator` for the
//! five digest variables — a faithful port of the parse/commit
//! state machine (`CommandLineConfigurator.java:53-340`,
//! `ConfigurationBuffer.java` `setVar`/`clearVar`/`storeValue`/
//! `processValues`/`commit`) specialized to the
//! `DigestRootConfiguration` schema: `digest.rsl-file` (1 path
//! arg, required, the default var), `digest.swc-path` (1 path
//! arg, required), `digest.signed` (bool, hidden), `version`
//! (bool), `help` (greedy keyword list). Leaf aliases are
//! auto-generated for the dotted names (`CommandLineConfigurator
//! .getAliases`), and `DigestConfiguration.getAliases` is empty.

use std::collections::HashMap;

/// One configuration variable's static shape.
#[derive(Debug, Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per ConfigurationInfo predicate, mirroring the Java info classes"
)]
pub struct VarInfo {
    pub name: &'static str,
    /// `getVarArgCount`: setter parameter count (1 for booleans,
    /// -1 for the greedy help list).
    pub arg_count: i32,
    pub arg_names: &'static [&'static str],
    pub is_bool: bool,
    pub is_path: bool,
    pub is_required: bool,
    pub is_hidden: bool,
    pub is_greedy: bool,
}

pub const RSL_FILE: VarInfo = VarInfo {
    name: "digest.rsl-file",
    arg_count: 1,
    arg_names: &["filename"],
    is_bool: false,
    is_path: true,
    is_required: true,
    is_hidden: false,
    is_greedy: false,
};
pub const SWC_PATH: VarInfo = VarInfo {
    name: "digest.swc-path",
    arg_count: 1,
    arg_names: &["path-element"],
    is_bool: false,
    is_path: true,
    is_required: true,
    is_hidden: false,
    is_greedy: false,
};
pub const SIGNED: VarInfo = VarInfo {
    name: "digest.signed",
    arg_count: 1,
    arg_names: &[],
    is_bool: true,
    is_path: false,
    is_required: false,
    is_hidden: true,
    is_greedy: false,
};
pub const VERSION: VarInfo = VarInfo {
    name: "version",
    arg_count: 1,
    arg_names: &[],
    is_bool: true,
    is_path: false,
    is_required: false,
    is_hidden: false,
    is_greedy: false,
};
pub const HELP: VarInfo = VarInfo {
    name: "help",
    arg_count: -1,
    arg_names: &["keyword"],
    is_bool: false,
    is_path: false,
    is_required: false,
    is_hidden: false,
    is_greedy: true,
};

pub const VARS: &[VarInfo] = &[RSL_FILE, SWC_PATH, SIGNED, VERSION, HELP];

/// Commit order (the buffer's `varList` introspection order;
/// empirically rsl-file, then swc-path, then signed).
pub const COMMIT_ORDER: &[&str] = &[RSL_FILE.name, SWC_PATH.name, SIGNED.name];
/// Required-var order for the post-commit `MissingRequirement`.
pub const REQUIRED_ORDER: &[&str] = &[RSL_FILE.name, SWC_PATH.name];

pub const DEFAULT_VAR: &str = RSL_FILE.name;
pub const SOURCE_COMMAND_LINE: &str = "command line";
const SOURCE_DEFAULTS: &str = "defaults";

fn var_info(name: &str) -> Option<&'static VarInfo> {
    VARS.iter().find(|v| v.name == name)
}

/// Leaf aliases (`getAliases`: leaf name -> dotted full name).
#[must_use]
pub fn unalias(var: &str) -> &str {
    match var {
        "rsl-file" => RSL_FILE.name,
        "swc-path" => SWC_PATH.name,
        "signed" => SIGNED.name,
        other => other,
    }
}

/// Reverse alias (full name -> leaf), for help display.
#[must_use]
pub fn leaf_alias(var: &str) -> Option<&'static str> {
    match var {
        "digest.rsl-file" => Some("rsl-file"),
        "digest.swc-path" => Some("swc-path"),
        "digest.signed" => Some("signed"),
        _ => None,
    }
}

/// A `ConfigurationException` in tool-facing shape: the source
/// column the console logger prefixes (`command line`), or none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    pub source: Option<String>,
    pub message: String,
}

impl ConfigError {
    fn new(source: &str, message: String) -> Self {
        ConfigError {
            source: Some(source.to_string()),
            message,
        }
    }
    fn no_source(message: String) -> Self {
        ConfigError {
            source: None,
            message,
        }
    }
    /// The `ConsoleLogger.log` line (without the trailing blank).
    #[must_use]
    pub fn error_line(&self) -> String {
        match &self.source {
            Some(s) => format!("{s}: Error: {}", self.message),
            None => format!("Error: {}", self.message),
        }
    }
    /// Whether `Mxmlc.processConfigurationException` prints the
    /// `Use 'digest -help' ...` suffix for this error.
    #[must_use]
    pub fn wants_help_suffix(&self) -> bool {
        match &self.source {
            None => true,
            Some(s) => s == SOURCE_COMMAND_LINE,
        }
    }
}

fn unknown_variable(var: &str, source: &str) -> ConfigError {
    ConfigError::new(source, format!("unknown configuration variable '{var}'"))
}
fn incorrect_count(expected: i32, passed: usize, var: &str, source: &str) -> ConfigError {
    ConfigError::new(
        source,
        format!("configuration variable '{var}' expected {expected} argument(s), got {passed}"),
    )
}

mod commit;
mod parse;

pub use commit::DigestConfig;

/// One stored configuration value list entry.
#[derive(Debug, Clone)]
struct Value {
    args: Vec<String>,
    source: String,
}

/// The configuration buffer (values + tokens) with the
/// `loadDefaults` seed values of `DigestTool.loadDefaults`.
#[derive(Debug, Default)]
pub struct Buffer {
    values: HashMap<String, Vec<Value>>,
    tokens: HashMap<String, String>,
}

impl Buffer {
    #[must_use]
    pub fn with_defaults() -> Self {
        let mut buf = Buffer::default();
        // loadDefaults errors are impossible for these literals.
        let _ = buf.set_var(RSL_FILE.name, vec![String::new()], SOURCE_DEFAULTS, false);
        let _ = buf.set_var(SWC_PATH.name, vec![String::new()], SOURCE_DEFAULTS, false);
        let _ = buf.set_var(
            SIGNED.name,
            vec!["false".to_string()],
            SOURCE_DEFAULTS,
            false,
        );
        buf
    }

    /// `getVar(var) != null`.
    #[must_use]
    pub fn has_var(&self, var: &str) -> bool {
        self.values.contains_key(unalias(var))
    }

    /// Raw (unexpanded) args of every stored value for `var`.
    #[must_use]
    pub fn var_raw_tokens(&self, var: &str) -> Vec<String> {
        self.values.get(unalias(var)).map_or_else(Vec::new, |vals| {
            vals.iter().flat_map(|v| v.args.iter().cloned()).collect()
        })
    }

    fn set_var(
        &mut self,
        var: &str,
        args: Vec<String>,
        source: &str,
        append: bool,
    ) -> Result<(), ConfigError> {
        let info = var_info(var).ok_or_else(|| unknown_variable(var, source))?;
        if info.arg_count != -1 && args.len() != usize::try_from(info.arg_count).unwrap_or(0) {
            return Err(incorrect_count(info.arg_count, args.len(), var, source));
        }
        self.store_value(
            var,
            Value {
                args,
                source: source.to_string(),
            },
            append,
            source,
        )
    }

    fn store_value(
        &mut self,
        var: &str,
        val: Value,
        append: bool,
        source: &str,
    ) -> Result<(), ConfigError> {
        if let Some(vals) = self.values.get_mut(var) {
            let first_source = vals.first().map_or("", |v| v.source.as_str());
            if !append && first_source != val.source {
                vals.clear();
            } else {
                // No digest variable allows multiple sets.
                return Err(ConfigError::new(
                    source,
                    format!("configuration variable '{var}' must only be set once"),
                ));
            }
            vals.push(val);
        } else {
            self.values.insert(var.to_string(), vec![val]);
        }
        Ok(())
    }

    fn clear_var(&mut self, var: &str, source: &str) -> Result<(), ConfigError> {
        if var_info(var).is_none() {
            return Err(unknown_variable(var, source));
        }
        self.values.remove(var);
        Ok(())
    }
}
