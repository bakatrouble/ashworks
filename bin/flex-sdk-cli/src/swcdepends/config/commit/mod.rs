//! `ConfigurationBuffer.commit` + the setters that are
//! observable from `swcdepends` (path-list expansion and its
//! `CannotOpen`/`NotDirectory` validations, version parsing,
//! RSL static-link interplay, the `dependency.*` vars). All
//! other setters are plain assignments in Java; here the
//! generic `buildArgList` type conversion (`processValues`
//! token expansion, boolean/integer/long checks) runs for
//! every var and the converted values are then dispatched.
//!
//! Commit order: the reference's `varList` reflection order is
//! nondeterministic across JVM runs for multi-error configs
//! (proven by back-to-back reference runs with two bad vars),
//! so a fixed order is used: `target-player` and the RSL
//! static-link pair first (empirically stable), then
//! alphabetical, with soft prerequisites (`compiler.locale`
//! before the path vars, `dependency.show-external-classes`
//! before `dependency.show-types`) committed recursively.

use std::collections::HashSet;

use super::{AVAILABLE_LOCALES_CSV, Buffer, ConfigError, Value, var_info};

mod dispatch;
mod paths;

pub use paths::resolve_virtual_file;

/// Committed configuration state the tool (and its validate
/// phase) reads.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per committed setter flag, mirroring the Java config fields"
)]
pub struct Committed {
    pub target_player_major: i32,
    pub target_player_minor: i32,
    pub locales: Vec<String>,
    pub library_path: Vec<String>,
    pub external_library_path: Vec<String>,
    pub include_libraries: Vec<String>,
    pub source_path: Vec<String>,
    pub theme_files: Vec<String>,
    pub rsl_swcs: Vec<String>,
    pub static_link_rsl: bool,
    static_link_source: Option<String>,
    pub show_externs: bool,
    pub show_types: bool,
    pub desired_types: Vec<String>,
    pub show_swcs: Vec<String>,
    pub minimize: bool,
    pub warnings: bool,
    pub output: Option<String>,
    pub dump_config: Option<String>,
    pub file_specs: Vec<String>,
    pub keep_generated_actionscript: bool,
    pub keep_generated_signatures: bool,
    pub signature_directory: Option<String>,
}

impl Default for Committed {
    fn default() -> Self {
        Committed {
            target_player_major: 11,
            target_player_minor: 1,
            locales: Vec::new(),
            library_path: Vec::new(),
            external_library_path: Vec::new(),
            include_libraries: Vec::new(),
            source_path: Vec::new(),
            theme_files: Vec::new(),
            rsl_swcs: Vec::new(),
            static_link_rsl: true,
            static_link_source: None,
            show_externs: false,
            show_types: false,
            desired_types: Vec::new(),
            show_swcs: Vec::new(),
            minimize: true,
            warnings: true,
            output: None,
            dump_config: None,
            file_specs: Vec::new(),
            keep_generated_actionscript: true,
            keep_generated_signatures: false,
            signature_directory: None,
        }
    }
}

impl Committed {
    /// `Configuration.getRslExcludedLibraries`.
    #[must_use]
    pub fn rsl_excluded(&self) -> Vec<String> {
        if self.static_link_rsl {
            Vec::new()
        } else {
            self.rsl_swcs.clone()
        }
    }
    fn set_override_static(&mut self, value: bool) {
        if self.static_link_source.as_deref() == Some("command line") {
            return;
        }
        self.static_link_rsl = value;
    }
}

/// Soft prerequisites committed before their dependents
/// (`getSoftPrerequisites` in the Java info classes).
fn soft_prereqs(var: &str) -> &'static [&'static str] {
    match var {
        "compiler.library-path"
        | "compiler.external-library-path"
        | "compiler.include-libraries"
        | "compiler.source-path" => &["compiler.locale"],
        "dependency.show-types" => &["dependency.show-external-classes"],
        _ => &[],
    }
}

/// `ConfigurationBuffer.processValues` (depth 100).
pub fn process_values(
    buf: &Buffer,
    var: &str,
    args: &[String],
    source: &str,
    line: i32,
) -> Result<Vec<String>, ConfigError> {
    let mut out = Vec::with_capacity(args.len());
    for arg in args {
        let mut current = arg.clone();
        let mut replacements = 0usize;
        while let Some(open) = current.find("${") {
            let Some(close) = current[open + 2..].find('}').map(|c| c + open + 2) else {
                return Err(ConfigError::at(
                    source,
                    line,
                    format!(
                        "\"configuration variable '{var}' contains token sequence without closing '}}'"
                    ),
                ));
            };
            let token = current[open + 2..close].to_string();
            let Some(value) = buf.get_token(&token) else {
                return Err(ConfigError::at(
                    source,
                    line,
                    format!(
                        "configuration variable '{var}' value contains unknown token '{token}'"
                    ),
                ));
            };
            current = format!("{}{}{}", &current[..open], value, &current[close + 1..]);
            replacements += 1;
            if replacements >= 100 && current.contains("${") {
                return Err(ConfigError::at(
                    source,
                    line,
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

/// `peekConfigurationVar`: stored values with token expansion.
pub fn peek_values(buf: &Buffer, var: &str) -> Result<Option<Vec<Value>>, ConfigError> {
    let Some(vals) = buf.var_values(var) else {
        return Ok(None);
    };
    let mut out = Vec::with_capacity(vals.len());
    for v in vals {
        let args = process_values(buf, var, &v.args, &v.source, v.line)?;
        out.push(Value {
            args,
            source: v.source.clone(),
            line: v.line,
            context: v.context.clone(),
        });
    }
    Ok(Some(out))
}

/// `peekSimpleConfigurationVar` (first expanded arg or `""`).
pub fn peek_simple(buf: &Buffer, var: &str) -> Result<String, ConfigError> {
    match peek_values(buf, var)? {
        Some(vals) => Ok(vals
            .first()
            .and_then(|v| v.args.first())
            .cloned()
            .unwrap_or_default()),
        None => Ok(String::new()),
    }
}

fn type_mismatch(kind: &str, value: &str, var: &str, source: &str, line: i32) -> ConfigError {
    let what = match kind {
        "Bool" => "requires 'true' or 'false'",
        "Int" => "requires an integer",
        _ => "requires a long",
    };
    ConfigError::at(
        source,
        line,
        format!("configuration variable '{var}' {what}, got '{value}'"),
    )
}

/// `Integer.decode` / `Long.decode` (sign, `0x`/`#` hex, leading
/// `0` octal). Returns `None` on format/range failure.
pub fn java_decode(s: &str) -> Option<i64> {
    let (sign, rest) = if let Some(r) = s.strip_prefix('-') {
        (-1i128, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (1i128, r)
    } else {
        (1i128, s)
    };
    if rest.is_empty() {
        return None;
    }
    let (digits, radix): (&str, u32) =
        if let Some(r) = rest.strip_prefix("0x").or(rest.strip_prefix("0X")) {
            (r, 16)
        } else if let Some(r) = rest.strip_prefix('#') {
            (r, 16)
        } else if rest.len() > 1 && rest.starts_with('0') {
            (rest, 8)
        } else {
            (rest, 10)
        };
    if digits.is_empty() {
        return None;
    }
    i128::from_str_radix(digits, radix).ok().and_then(|v| {
        let signed = sign * v;
        if signed < i128::from(i64::MIN) || signed > i128::from(i64::MAX) {
            None
        } else {
            i64::try_from(signed).ok()
        }
    })
}

/// Convert one expanded arg per its declared type
/// (`buildArgList`). Bool errors report the trimmed/lowercased
/// value, as in Java.
fn convert(
    kind: &str,
    arg: &str,
    var: &str,
    source: &str,
    line: i32,
) -> Result<String, ConfigError> {
    match kind {
        "Bool" => {
            let v = arg.trim().to_lowercase();
            if v == "true" || v == "false" {
                Ok(v)
            } else {
                Err(type_mismatch("Bool", &v, var, source, line))
            }
        }
        "Int" | "Long" => match java_decode(arg) {
            Some(v) => Ok(v.to_string()),
            None => Err(type_mismatch(kind, arg, var, source, line)),
        },
        _ => Ok(arg.to_string()),
    }
}

pub(super) struct Committer<'a> {
    pub(super) buf: &'a Buffer,
    pub(super) state: Committed,
    pub(super) done: HashSet<String>,
}

impl Committer<'_> {
    fn commit_variable(&mut self, var: &str) -> Result<(), ConfigError> {
        for pre in soft_prereqs(var) {
            if !self.done.contains(*pre) && self.buf.has_var(pre) {
                self.commit_variable(pre)?;
            }
        }
        if self.done.contains(var) {
            return Ok(());
        }
        self.done.insert(var.to_string());
        let Some(vals) = self.buf.var_values(var).cloned() else {
            return Ok(());
        };
        let Some(info) = var_info(var) else {
            return Ok(());
        };
        for val in &vals {
            let expanded = process_values(self.buf, var, &val.args, &val.source, val.line)?;
            let args = if info.arg_count == -1 {
                expanded
            } else {
                let mut out = Vec::with_capacity(expanded.len());
                for (i, a) in expanded.iter().enumerate() {
                    let kind = info
                        .arg_types
                        .get(i)
                        .or_else(|| info.arg_types.last())
                        .copied()
                        .unwrap_or("Str");
                    out.push(convert(kind, a, var, &val.source, val.line)?);
                }
                out
            };
            self.dispatch(var, &args, val)?;
        }
        Ok(())
    }
}

fn missing_argument(argument: &str, val: &Value) -> ConfigError {
    ConfigError::at(
        &val.source,
        val.line,
        format!(
            "configuration variable 'runtime-shared-library-path' requires a value for '{argument}'"
        ),
    )
}

/// `ConfigurationBuffer.commit`: iterate the fixed order,
/// committing soft prerequisites recursively.
pub fn commit_buffer(buf: &Buffer) -> Result<Committed, ConfigError> {
    let mut order: Vec<&'static str> = vec![
        "target-player",
        "static-link-runtime-shared-libraries",
        "runtime-shared-library-path",
    ];
    let mut names: Vec<&'static str> = super::SCHEMA.iter().map(|t| t.0).collect();
    names.sort_unstable();
    for n in names {
        if !order.contains(&n) {
            order.push(n);
        }
    }
    let mut committer = Committer {
        buf,
        state: Committed::default(),
        done: HashSet::new(),
    };
    for var in order {
        if buf.has_var(var) {
            committer.commit_variable(var)?;
        }
    }
    Ok(committer.state)
}
