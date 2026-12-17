//! Token context: `-flexlib` / `-configname` plus custom
//! `+name=value` tokens for `${…}` expansion
//! (`ConfigurationBuffer.getToken`, `ConfigurationBuffer.java:274-289`).

use crate::system::system_property;

/// Token context: `-flexlib` (defaults to `application.home/frameworks` or
/// `"."` in Java; here `--flexlib` / `FLEX_HOME` / `"."`) and `-configname`
/// (default `"flex"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenContext {
    pub flexlib: String,
    pub configname: String,
    /// Custom `+name=value` command-line tokens
    /// (`CommandLineConfigurator` START mode, `setToken`): user-defined
    /// `${name}` substitutions layered over the built-ins.
    pub custom_tokens: Vec<(String, String)>,
}

impl TokenContext {
    pub fn new(flexlib: impl Into<String>, configname: impl Into<String>) -> Self {
        Self {
            flexlib: flexlib.into(),
            configname: configname.into(),
            custom_tokens: Vec::new(),
        }
    }

    /// Attach custom `+name=value` tokens (later definitions win, like
    /// repeated `setToken` calls on the Java buffer).
    #[must_use]
    pub fn with_custom_tokens(mut self, custom: Vec<(String, String)>) -> Self {
        self.custom_tokens = custom;
        self
    }

    /// Token value lookup mirroring `ConfigurationBuffer.getToken`
    /// (`ConfigurationBuffer.java:274-289`): buffer tokens first
    /// (`flexlib`/`configname`/custom), then the `System.getProperty`
    /// fallback — modeled here by the well-known properties the JVM
    /// always sets. `None` means the reference throws `UNKNOWN_TOKEN`.
    #[must_use]
    pub fn token_value(&self, token: &str) -> Option<String> {
        match token {
            "flexlib" => Some(self.flexlib.clone()),
            "configname" => Some(self.configname.clone()),
            _ => {
                if let Some((_, value)) = self
                    .custom_tokens
                    .iter()
                    .rev()
                    .find(|(name, _)| name == token)
                {
                    return Some(value.clone());
                }
                system_property(token)
            }
        }
    }

    /// Default config path: `${flexlib}/${configname}-config.xml`
    /// (`DefaultsConfigurator.loadMinimumDefaults`).
    #[must_use]
    pub fn default_config_path(&self) -> String {
        format!("{}/{}-config.xml", self.flexlib, self.configname)
    }
}
