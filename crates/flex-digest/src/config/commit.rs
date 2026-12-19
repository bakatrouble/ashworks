//! Commit path: `${token}` expansion (`processValues`),
//! boolean conversion, and the three digest setters with
//! their `ConfigurationException` validations.

use std::collections::HashSet;
use std::path::Path;

use super::{Buffer, COMMIT_ORDER, ConfigError, REQUIRED_ORDER, RSL_FILE, SIGNED, SWC_PATH};

/// Committed digest configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestConfig {
    pub rsl_file: String,
    pub swc_path: String,
    pub signed: bool,
}

impl Buffer {
    /// `processValues`: `${token}` expansion (depth 100).
    fn process_values(
        &self,
        var: &str,
        args: &[String],
        source: &str,
    ) -> Result<Vec<String>, ConfigError> {
        let mut out = Vec::with_capacity(args.len());
        for arg in args {
            let mut current = arg.clone();
            let mut replacements = 0usize;
            while let Some(open) = current.find("${") {
                let Some(close) = current[open + 2..].find('}').map(|c| c + open + 2) else {
                    return Err(ConfigError::new(
                        source,
                        format!(
                            "\"configuration variable '{var}' contains token sequence without closing '}}'"
                        ),
                    ));
                };
                let token = &current[open + 2..close];
                let Some(value) = self.token_value(token) else {
                    return Err(ConfigError::new(
                        source,
                        format!(
                            "configuration variable '{var}' value contains unknown token '{token}'"
                        ),
                    ));
                };
                current = format!("{}{}{}", &current[..open], value, &current[close + 1..]);
                replacements += 1;
                if replacements >= 100 {
                    return Err(ConfigError::new(
                        source,
                        format!(
                            "configuration variable '{var}' value contains too many levels of recursive token indirection"
                        ),
                    ));
                }
            }
            out.push(current);
        }
        Ok(out)
    }

    fn token_value(&self, token: &str) -> Option<String> {
        if let Some(v) = self.tokens.get(token) {
            return Some(v.clone());
        }
        system_property(token)
    }

    /// `ConfigurationBuffer.commit` + the three digest setters.
    pub fn commit(&self) -> Result<DigestConfig, ConfigError> {
        let mut cfg = DigestConfig {
            rsl_file: String::new(),
            swc_path: String::new(),
            signed: false,
        };
        let mut committed: HashSet<&str> = HashSet::new();
        for var in COMMIT_ORDER {
            let Some(vals) = self.values.get(*var) else {
                continue;
            };
            for val in vals {
                let args = self.process_values(var, &val.args, &val.source)?;
                if *var == RSL_FILE.name {
                    cfg.rsl_file = cfg_rsl_file(&args[0])?;
                } else if *var == SWC_PATH.name {
                    cfg.swc_path = cfg_swc_path(&args[0])?;
                } else if *var == SIGNED.name {
                    cfg.signed = cfg_signed(&args[0], &val.source)?;
                }
                committed.insert(var);
            }
        }
        for req in REQUIRED_ORDER {
            if !committed.contains(req) {
                return Err(ConfigError::no_source(format!(
                    "configuration variable '{req}' was not set"
                )));
            }
        }
        Ok(cfg)
    }
}

fn cfg_rsl_file(file: &str) -> Result<String, ConfigError> {
    if file.is_empty() {
        return Err(ConfigError::no_source(
            "configuration variable 'rsl-file' requires a value for 'filename'".to_string(),
        ));
    }
    let path = Path::new(file);
    if !path.exists() {
        return Err(ConfigError::no_source(format!(
            "could not open '{file}' while processing configuration variable 'rsl-file' "
        )));
    }
    if !path.is_file() {
        return Err(ConfigError::no_source(format!("'{file}' is not a file")));
    }
    Ok(file.to_string())
}

fn cfg_swc_path(path: &str) -> Result<String, ConfigError> {
    if path.is_empty() {
        return Err(ConfigError::no_source(
            "configuration variable 'swc-path' requires a value for 'path-element'".to_string(),
        ));
    }
    Ok(path.to_string())
}

fn cfg_signed(value: &str, source: &str) -> Result<bool, ConfigError> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(ConfigError::new(
            source,
            format!(
                "configuration variable '{}' requires 'true' or 'false', got '{value}'",
                SIGNED.name
            ),
        )),
    }
}
fn system_property(token: &str) -> Option<String> {
    match token {
        "file.separator" => Some("/".to_string()),
        "path.separator" => Some(":".to_string()),
        "line.separator" => Some("\n".to_string()),
        "user.dir" => std::env::current_dir()
            .ok()
            .map(|p| p.to_string_lossy().into_owned()),
        "user.home" => std::env::var_os("HOME").map(|v| v.to_string_lossy().into_owned()),
        "user.name" => std::env::var_os("USER").map(|v| v.to_string_lossy().into_owned()),
        _ => None,
    }
}
