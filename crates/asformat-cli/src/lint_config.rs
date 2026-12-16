//! `aslint-config.xml` loading (FLEX-21 slices 4–6): the
//! smallest faithful subset of Royale's configuration system
//! (full audit: `docs/workflow/formatter-linter.md` §7).
//!
//! Royale's `Configurator` loads `-load-config` files, then a
//! local `aslint-config.xml` against `user.dir` (unless
//! `skip-local-config-file`), then re-applies the command line
//! on top. Slice 6 adds its two remaining deferred elements,
//! with semantics verified against `develop` source — note
//! `<load-config>` does **not** recurse in Royale: `loadConfig()`
//! runs once, before any file loads, over CLI-peeked values
//! only; an in-file `<load-config>` is existence-validated at
//! commit (`setLoadConfig` → `resolvePathStrict`) and otherwise
//! inert, so the referenced file's values never load. `<files>`
//! feeds `Configuration.files` (the same variable CLI
//! positionals fill): a later source replaces an earlier one
//! unless `append="true"` (`storeValue` cross-source clear),
//! and `LINTER` fatals on nonexistent entries.

use crate::lint::RuleId;
use crate::lint_config_parse::parse_config_text;
use std::fmt;
use std::path::{Path, PathBuf};

/// Royale rule elements `aslint` does not implement (space-separated).
pub(crate) const UNSUPPORTED_RULES: &str = "line-comment-position local-var-param-name local-var-shadows-field missing-semicolon mxml-empty-attr mxml-id no-constructor-dispatch no-string-event no-this-closure";

/// Royale non-rule variables deferred by this slice.
pub(crate) const DEFERRED_VARS: &str = "help version";

/// One fatal configuration problem, rendered by the CLI as
/// `aslint: <source>[:<line>]: <message>` on stderr (exit 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ConfigError {
    pub(crate) source: String,
    pub(crate) line: Option<u32>,
    pub(crate) message: String,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "{}:{}: {}", self.source, line, self.message),
            None => write!(f, "{}: {}", self.source, self.message),
        }
    }
}

impl std::error::Error for ConfigError {}

/// One rule's configured value: a boolean toggle, or an
/// integer threshold for the integer-valued rules
/// (`max-params` / `max-block-depth`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConfigValue {
    Toggle(bool),
    Int(u32),
}

/// One parsed config file. `load_configs` are inert existence
/// checks (Royale never loads them from a file — see module
/// doc); `files` is the slice-6 `<files>` list in document
/// order, where `files_first_append` records the first
/// element's `append` attribute for cross-file replacement.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ParsedConfig {
    pub(crate) entries: Vec<(RuleId, ConfigValue)>,
    pub(crate) skip_local: Option<bool>,
    pub(crate) ignore_parsing_problems: Option<bool>,
    pub(crate) load_configs: Vec<(String, u32)>,
    pub(crate) files: Vec<String>,
    pub(crate) files_present: bool,
    pub(crate) files_first_append: bool,
}

/// Apply one file's values in document order onto the layered
/// options being built (toggles adjust the enabled set;
/// integer thresholds go through `set_int_rule`, which keeps
/// the two in sync).
pub(crate) fn apply_config(opts: &mut crate::lint::LintOptions, cfg: &ParsedConfig) {
    for (rule, value) in &cfg.entries {
        match value {
            ConfigValue::Toggle(on) => {
                if *on {
                    opts.enabled.insert(*rule);
                    let default = crate::lint::LintOptions::default_int_value(*rule);
                    if default.is_some() && opts.int_value(*rule).is_none() {
                        opts.set_int_rule(*rule, default);
                    }
                } else {
                    opts.set_int_rule(*rule, None);
                }
            }
            ConfigValue::Int(threshold) => opts.set_int_rule(*rule, Some(*threshold)),
        }
    }
}

/// Read, parse and validate one config file. Validation covers
/// the in-file `<load-config>` references (slice 6): each must
/// resolve — relative refs against the including file's
/// directory, mirroring `resolvePathStrict`'s context handling
/// (a local file's context is null in Royale, i.e. `user.dir`,
/// which our `path.parent()` of the joined discovery path
/// reproduces) — to an existing path, else a fatal problem at
/// the reference's line. The referenced file is NOT loaded.
pub(crate) fn load_config_file(path: &Path) -> Result<ParsedConfig, ConfigError> {
    let source = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|e| ConfigError {
        source: source.clone(),
        line: None,
        message: e.to_string(),
    })?;
    let cfg = parse_config_text(&text, &source)?;
    let base = path.parent().unwrap_or_else(|| Path::new(""));
    for (referenced, line) in &cfg.load_configs {
        let resolved = resolve_against(base, referenced);
        if referenced.is_empty() || !resolved.exists() {
            return Err(ConfigError {
                source: source.clone(),
                line: Some(*line),
                message: format!("load-config file does not exist: '{referenced}'"),
            });
        }
    }
    Ok(cfg)
}

fn resolve_against(base: &Path, entry: &str) -> PathBuf {
    let p = Path::new(entry);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        base.join(p)
    }
}

/// The config layer resolved over defaults + explicit files +
/// local file (CLI rule/ignore/files precedence is applied by
/// the CLI on top of this). `config_dir` plays Royale's
/// `user.dir`: local discovery and relative `<files>` entries
/// resolve against it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LayeredConfig {
    pub(crate) opts: crate::lint::LintOptions,
    pub(crate) files: Vec<PathBuf>,
}

pub(crate) fn load_layered(
    explicit: &[PathBuf],
    config_dir: &Path,
    skip_local_cli: bool,
) -> Result<LayeredConfig, ConfigError> {
    let mut layered = LayeredConfig {
        opts: crate::lint::LintOptions::default(),
        files: Vec::new(),
    };
    let mut explicit_skip: Option<bool> = None;
    for path in explicit {
        let cfg = load_config_file(path)?;
        if let Some(skip) = cfg.skip_local {
            explicit_skip = Some(skip);
        }
        apply_layer(&mut layered, &cfg, config_dir);
    }
    let skip_local = skip_local_cli || explicit_skip.unwrap_or(false);
    let local = config_dir.join("aslint-config.xml");
    if !skip_local && local.exists() {
        // A local file's own `skip-local-config-file` cannot
        // un-load itself (see the doc).
        let cfg = load_config_file(&local)?;
        apply_layer(&mut layered, &cfg, config_dir);
    }
    Ok(layered)
}

fn apply_layer(layered: &mut LayeredConfig, cfg: &ParsedConfig, config_dir: &Path) {
    apply_config(&mut layered.opts, cfg);
    if let Some(ignore) = cfg.ignore_parsing_problems {
        layered.opts.ignore_parsing_problems = ignore;
    }
    if cfg.files_present {
        if !cfg.files_first_append {
            layered.files.clear();
        }
        layered
            .files
            .extend(cfg.files.iter().map(|e| resolve_against(config_dir, e)));
    }
}
