//! Typed read view over a [`ConfigBuffer`]: the layer a typed
//! compile API consumes instead of the argv-shaped structs.
//! Conversion is checked: a stored value of the wrong variant
//! for the row's kind is an error, never a silent default.

use crate::buffer::{ConfigBuffer, Value};
use crate::table::row;

/// Failure to read a row as its typed view field type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewError(pub String);

impl std::fmt::Display for ViewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for ViewError {}

fn opt_bool(buffer: &ConfigBuffer, id: &str) -> Result<Option<bool>, ViewError> {
    match buffer.get(id) {
        None => Ok(None),
        Some(tracked) => match &tracked.value {
            Value::Bool(b) => Ok(Some(*b)),
            other => Err(ViewError(format!(
                "option '{id}' holds {other:?}, expected bool"
            ))),
        },
    }
}

fn opt_string(buffer: &ConfigBuffer, id: &str) -> Result<Option<String>, ViewError> {
    match buffer.get(id) {
        // Absent and present-with-no-value both read as None,
        // exactly like the current Option<String> fields; the
        // buffer keeps the distinction (see `is_present`).
        None => Ok(None),
        Some(tracked) => match &tracked.value {
            Value::Str(s) => Ok(Some(s.clone())),
            Value::PresentNoValue => Ok(None),
            other => Err(ViewError(format!(
                "option '{id}' holds {other:?}, expected string"
            ))),
        },
    }
}

fn string_list(buffer: &ConfigBuffer, id: &str) -> Result<Vec<String>, ViewError> {
    match buffer.get(id) {
        None => Ok(Vec::new()),
        Some(tracked) => match &tracked.value {
            Value::List(list) => Ok(list.clone()),
            other => Err(ViewError(format!(
                "option '{id}' holds {other:?}, expected list"
            ))),
        },
    }
}

/// The compc `Toggles` fields as a typed view.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TogglesView {
    pub compute_digest: Option<bool>,
    pub debug: Option<bool>,
    pub omit_trace_statements: Option<bool>,
    pub jobs: Option<String>,
    pub benchmark: Option<String>,
    pub benchmark_compiler_details: Option<String>,
    pub strict: Option<String>,
    pub allow_source_path_overlap: Option<bool>,
    pub verbose_stacktraces: Option<String>,
    pub incremental_cache_dir: Option<String>,
    pub watch: Option<bool>,
}

/// The shared-group fields as a typed view.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SharedView {
    pub output: Option<String>,
    pub diagnostics_format: Option<String>,
    pub flexlib: Option<String>,
    pub configname: Option<String>,
    pub load_config: Vec<String>,
}

/// Both views, built in one checked pass.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PrototypeView {
    pub toggles: TogglesView,
    pub shared: SharedView,
}

impl PrototypeView {
    pub fn from_buffer(buffer: &ConfigBuffer) -> Result<Self, ViewError> {
        // Sanity: every row the view reads exists in the table.
        for id in [
            "compute_digest",
            "debug",
            "omit_trace_statements",
            "jobs",
            "benchmark",
            "benchmark_compiler_details",
            "strict",
            "allow_source_path_overlap",
            "verbose_stacktraces",
            "incremental_cache_dir",
            "watch",
            "output",
            "diagnostics_format",
            "flexlib",
            "configname",
            "load_config",
        ] {
            if row(id).is_none() {
                return Err(ViewError(format!("option '{id}' not in table")));
            }
        }
        Ok(Self {
            toggles: TogglesView {
                compute_digest: opt_bool(buffer, "compute_digest")?,
                debug: opt_bool(buffer, "debug")?,
                omit_trace_statements: opt_bool(buffer, "omit_trace_statements")?,
                jobs: opt_string(buffer, "jobs")?,
                benchmark: opt_string(buffer, "benchmark")?,
                benchmark_compiler_details: opt_string(buffer, "benchmark_compiler_details")?,
                strict: opt_string(buffer, "strict")?,
                allow_source_path_overlap: opt_bool(buffer, "allow_source_path_overlap")?,
                verbose_stacktraces: opt_string(buffer, "verbose_stacktraces")?,
                incremental_cache_dir: opt_string(buffer, "incremental_cache_dir")?,
                watch: opt_bool(buffer, "watch")?,
            },
            shared: SharedView {
                output: opt_string(buffer, "output")?,
                diagnostics_format: opt_string(buffer, "diagnostics_format")?,
                flexlib: opt_string(buffer, "flexlib")?,
                configname: opt_string(buffer, "configname")?,
                load_config: string_list(buffer, "load_config")?,
            },
        })
    }
}

/// The tolerant `-benchmark` reading the compc library applies
/// today (`library::benchmark_enabled` behaviour, documented on
/// the field in `toggles.rs:51-55`): bare/`true`/`1` on,
/// `false`/`0`/unparseable off. The typed API needs this
/// conversion precisely because the buffer kind (`String`) and
/// the resolved-config kind (`bool` in `FlexConfig`) differ.
pub fn benchmark_enabled(raw: Option<&str>, present_without_value: bool) -> bool {
    if present_without_value {
        return true;
    }
    match raw {
        None => false,
        Some("true" | "1") => true,
        Some(_) => false,
    }
}
