//! `ashworks.toml` parsing: unknown-key and type-error reporting with TOML
//! line numbers, plus structural validation. The field types live in
//! `types`; resolution into targets lives in `resolve`.

use super::types::{CompilerOptions, FrameDef, ProjectFile};

/// Compiler-option keys shared by `[compiler]` and each target's
/// `compiler` table (kept in sync with [`CompilerOptions`] renames).
pub(crate) const COMPILER_KEYS: &[&str] = &[
    "source-path",
    "library-path",
    "external-library-path",
    "locale",
    "theme",
    "namespace",
    "load-config",
    "include-libraries",
    "runtime-shared-library-path",
    "runtime-shared-libraries",
    "defines",
    "externs",
    "includes",
    "keep-as3-metadata",
    "frames",
    "target-player",
    "swf-version",
    "debug",
    "optimize",
    "strict",
    "accessible",
    "use-network",
    "warnings",
    "show-actionscript-warnings",
    "show-binding-warnings",
    "show-deprecation-warnings",
    "keep-generated-actionscript",
    "static-link-runtime-shared-libraries",
    "default-size",
    "default-background-color",
    "default-frame-rate",
    "default-script-limits",
    "benchmark",
    "benchmark-compiler-details",
    "jobs",
];

const PROJECT_KEYS: &[&str] = &["name", "flexlib"];
const TARGET_KEYS: &[&str] = &["name", "kind", "main", "output", "compiler"];
const FRAME_KEYS: &[&str] = &["label", "classes"];

/// A project-file error: `message` plus the 1-based TOML `line` when one
/// is known (unknown-key and type errors carry one; cross-entry semantic
/// errors usually do not).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectError {
    /// Human-readable error body (no path prefix; the caller adds it).
    pub message: String,
    /// 1-based line in the TOML file, when known.
    pub line: Option<usize>,
}

impl std::fmt::Display for ProjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            Some(line) => write!(f, "line {line}: {}", self.message),
            None => write!(f, "{}", self.message),
        }
    }
}

impl std::error::Error for ProjectError {}

fn err(message: impl Into<String>, line: Option<usize>) -> ProjectError {
    ProjectError {
        message: message.into(),
        line,
    }
}

/// The 1-based line of a `key =` var assignment in `text` (first match;
/// used only to locate unknown/validation errors for reporting).
pub(crate) fn find_key_line(text: &str, key: &str) -> Option<usize> {
    let plain = [key.to_string(), format!("\"{key}\""), format!("'{key}'")];
    for (idx, raw) in text.lines().enumerate() {
        let trimmed = raw.trim_start();
        for pattern in &plain {
            if let Some(rest) = trimmed.strip_prefix(pattern.as_str())
                && rest.trim_start().starts_with('=')
            {
                return Some(idx + 1);
            }
        }
    }
    for (idx, raw) in text.lines().enumerate() {
        if raw.contains(key) && raw.contains('=') {
            return Some(idx + 1);
        }
    }
    None
}

/// Extract the 1-based line from a `toml` error's rendered first line
/// (`TOML parse error at line N, column M`).
fn toml_error_line(rendered: &str) -> Option<usize> {
    let first = rendered.lines().next()?;
    let after = first.split("at line ").nth(1)?;
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn from_toml_error(error: &toml::de::Error) -> ProjectError {
    let rendered = error.to_string();
    err(error.message().to_string(), toml_error_line(&rendered))
}

fn unknown_key(text: &str, key: &str, context: &str) -> ProjectError {
    err(
        format!("unknown key '{key}' in {context}"),
        find_key_line(text, key),
    )
}

fn check_table_keys(
    text: &str,
    table: &toml::Table,
    allowed: &[&str],
    context: &str,
) -> Result<(), ProjectError> {
    for key in table.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(unknown_key(text, key, context));
        }
    }
    Ok(())
}

fn check_compiler_table(text: &str, table: &toml::Table) -> Result<(), ProjectError> {
    check_table_keys(text, table, COMPILER_KEYS, "[compiler]")?;
    if let Some(toml::Value::Array(frames)) = table.get("frames") {
        for frame in frames {
            if let Some(frame_table) = frame.as_table() {
                check_table_keys(text, frame_table, FRAME_KEYS, "frames entry")?;
            }
        }
    }
    Ok(())
}

/// Walk the generic TOML value and reject unknown keys at every schema
/// level (serde alone does not guarantee this through every nesting).
fn check_unknown_keys(text: &str, root: &toml::Value) -> Result<(), ProjectError> {
    let Some(table) = root.as_table() else {
        return Ok(());
    };
    check_table_keys(
        text,
        table,
        &["project", "compiler", "target"],
        "ashworks.toml",
    )?;
    if let Some(toml::Value::Table(project)) = table.get("project") {
        check_table_keys(text, project, PROJECT_KEYS, "[project]")?;
    }
    if let Some(toml::Value::Table(compiler)) = table.get("compiler") {
        check_compiler_table(text, compiler)?;
    }
    if let Some(toml::Value::Array(targets)) = table.get("target") {
        for target in targets {
            let Some(target_table) = target.as_table() else {
                continue;
            };
            check_table_keys(text, target_table, TARGET_KEYS, "[[target]]")?;
            if let Some(toml::Value::Table(compiler)) = target_table.get("compiler") {
                check_compiler_table(text, compiler)?;
            }
        }
    }
    Ok(())
}

fn non_empty_list(
    text: &str,
    field: &str,
    values: &[String],
    context: &str,
) -> Result<(), ProjectError> {
    if values.iter().any(|v| v.trim().is_empty()) {
        return Err(err(
            format!("{context}: '{field}' entries must not be empty"),
            find_key_line(text, field),
        ));
    }
    Ok(())
}

fn validate_frames(text: &str, frames: &[FrameDef], context: &str) -> Result<(), ProjectError> {
    for frame in frames {
        let bad_label =
            frame.label.is_empty() || frame.label.chars().any(|c| c == ',' || c.is_whitespace());
        if bad_label {
            return Err(err(
                format!(
                    "{context}: frames label '{}' must be non-empty without commas or whitespace",
                    frame.label
                ),
                find_key_line(text, "frames"),
            ));
        }
        // `FramesConfiguration.cfgFrame` (`FramesConfiguration.java:73-74`):
        // fewer than label+classname args is `BadFrameParameters`.
        if frame.classes.is_empty() {
            return Err(err(
                format!(
                    "{context}: frames entry '{}' must name at least one class",
                    frame.label
                ),
                find_key_line(text, "frames"),
            ));
        }
        if frame
            .classes
            .iter()
            .any(|c| c.is_empty() || c.chars().any(|ch| ch == ',' || ch.is_whitespace()))
        {
            return Err(err(
                format!(
                    "{context}: frames entry '{}' class names must be non-empty without commas or whitespace",
                    frame.label
                ),
                find_key_line(text, "frames"),
            ));
        }
    }
    Ok(())
}

fn validate_compiler(
    text: &str,
    opts: &CompilerOptions,
    context: &str,
) -> Result<(), ProjectError> {
    let lists: [(&str, &[String]); 14] = [
        ("source-path", &opts.source_path),
        ("library-path", &opts.library_path),
        ("external-library-path", &opts.external_library_path),
        ("locale", &opts.locale),
        ("theme", &opts.theme),
        ("namespace", &opts.namespace),
        ("load-config", &opts.load_config),
        ("include-libraries", &opts.include_libraries),
        (
            "runtime-shared-library-path",
            &opts.runtime_shared_library_path,
        ),
        ("runtime-shared-libraries", &opts.runtime_shared_libraries),
        ("defines", &opts.defines),
        ("externs", &opts.externs),
        ("includes", &opts.includes),
        ("keep-as3-metadata", &opts.keep_as3_metadata),
    ];
    for (field, values) in lists {
        non_empty_list(text, field, values, context)?;
    }
    if opts.target_player.as_deref().is_some_and(str::is_empty) {
        return Err(err(
            format!("{context}: 'target-player' must not be empty"),
            find_key_line(text, "target-player"),
        ));
    }
    if let Some(size) = &opts.default_size
        && size.len() != 2
    {
        return Err(err(
            format!("{context}: 'default-size' must be [width, height]"),
            find_key_line(text, "default-size"),
        ));
    }
    if let Some(limits) = &opts.default_script_limits
        && limits.len() != 2
    {
        return Err(err(
            format!(
                "{context}: 'default-script-limits' must be [max-recursion-depth, max-execution-time]"
            ),
            find_key_line(text, "default-script-limits"),
        ));
    }
    validate_frames(text, &opts.frames, context)
}

fn validate_file(text: &str, file: &ProjectFile) -> Result<(), ProjectError> {
    if file
        .project
        .name
        .as_deref()
        .is_some_and(|n| n.trim().is_empty())
    {
        return Err(err(
            "[project]: 'name' must not be empty",
            find_key_line(text, "name"),
        ));
    }
    if file
        .project
        .flexlib
        .as_deref()
        .is_some_and(|n| n.trim().is_empty())
    {
        return Err(err(
            "[project]: 'flexlib' must not be empty",
            find_key_line(text, "flexlib"),
        ));
    }
    validate_compiler(text, &file.compiler, "[compiler]")?;
    let mut names: Vec<&str> = Vec::new();
    let mut outputs: Vec<&str> = Vec::new();
    for target in &file.targets {
        if target.main.trim().is_empty() {
            return Err(err("[[target]]: 'main' must not be empty", None));
        }
        if target
            .output
            .as_deref()
            .is_some_and(|o| o.trim().is_empty())
        {
            return Err(err("[[target]]: 'output' must not be empty", None));
        }
        if let Some(name) = &target.name {
            if name.trim().is_empty() {
                return Err(err("[[target]]: 'name' must not be empty", None));
            }
            if names.contains(&name.as_str()) {
                return Err(err(format!("duplicate target name '{name}'"), None));
            }
            names.push(name);
        }
        if let Some(output) = &target.output {
            if outputs.contains(&output.as_str()) {
                return Err(err(format!("duplicate target output '{output}'"), None));
            }
            outputs.push(output);
        }
        validate_compiler(text, &target.compiler, "[[target]] compiler")?;
    }
    Ok(())
}

/// Parse and validate an `ashworks.toml` document. Unknown keys name the key;
/// TOML syntax/type errors carry the 1-based line.
pub fn parse_project_str(text: &str) -> Result<ProjectFile, ProjectError> {
    let value: toml::Value = match toml::from_str(text) {
        Ok(value) => value,
        Err(error) => return Err(from_toml_error(&error)),
    };
    check_unknown_keys(text, &value)?;
    let file: ProjectFile = toml::from_str(text).map_err(|e| from_toml_error(&e))?;
    validate_file(text, &file)?;
    Ok(file)
}
