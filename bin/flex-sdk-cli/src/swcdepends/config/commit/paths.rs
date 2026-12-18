//! Path-list expansion (`CompilerConfiguration.expandTokens`)
//! and `ConfigurationPathResolver.getVirtualFile` resolution.

use std::path::{Path, PathBuf};

use super::Committer;
use crate::swcdepends::config::{ConfigError, Value};

impl Committer<'_> {
    /// `CompilerConfiguration.expandTokens`: runtime tokens,
    /// target-player tokens, `{locale}` expansion, then
    /// resolution of every element to a canonical VirtualFile.
    pub(super) fn expand_tokens(
        &self,
        pathlist: &[String],
        val: &Value,
        var: &str,
    ) -> Result<Vec<String>, ConfigError> {
        let pg_home = std::env::var("PLAYERGLOBAL_HOME").ok();
        let air_home = std::env::var("AIR_HOME").ok();
        let pg = pg_home.as_deref().unwrap_or("{playerglobalHome}");
        let air = air_home.as_deref().unwrap_or("{airHome}");
        let major = self.state.target_player_major.to_string();
        let minor = self.state.target_player_minor.to_string();
        let mut expanded: Vec<String> = Vec::new();
        for elem in pathlist {
            let mut p = elem.replace("{playerglobalHome}", pg);
            p = p.replace("{airHome}", air);
            p = p.replace("{targetPlayerMajorVersion}", &major);
            p = p.replace("{targetPlayerMinorVersion}", &minor);
            if p.contains("{locale}") {
                for locale in &self.state.locales {
                    expanded.push(p.replace("{locale}", locale));
                }
            } else {
                expanded.push(p);
            }
        }
        let mut out = Vec::with_capacity(expanded.len());
        for p in &expanded {
            out.push(resolve_virtual_file(p, val.context.as_deref(), var, val)?);
        }
        Ok(out)
    }
}

/// `ConfigurationPathResolver.getVirtualFile` + `LocalFile`
/// canonical name: absolute paths must exist; with a context
/// (config-file value) relatives resolve only against it;
/// otherwise against the working directory. Missing files are
/// `CannotOpen` with the expanded path text.
pub fn resolve_virtual_file(
    path: &str,
    context: Option<&str>,
    var: &str,
    val: &Value,
) -> Result<String, ConfigError> {
    let candidate: PathBuf = if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else if let Some(ctx) = context {
        Path::new(ctx).join(path)
    } else {
        match std::env::current_dir() {
            Ok(cwd) => cwd.join(path),
            Err(_) => PathBuf::from(path),
        }
    };
    if candidate.exists() {
        let canon = std::fs::canonicalize(&candidate)
            .unwrap_or(candidate)
            .to_string_lossy()
            .into_owned();
        Ok(canon)
    } else {
        let _ = var;
        Err(ConfigError::at(
            &val.source,
            val.line,
            format!("unable to open '{path}'"),
        ))
    }
}
