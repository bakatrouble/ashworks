//! Structural validation of a parsed `ashworks.toml` (see `schema`
//! for parsing and span-carrying errors): empty entries, pair
//! shapes, frame entries, duplicate names/outputs.

use super::schema::{ProjectError, err_at_key};
use super::types::{CompilerOptions, FrameDef, ProjectFile};

const DIAGNOSTICS_FORMATS: &[&str] = &["text", "json", "sarif", "pretty", "short"];

fn non_empty_list(
    text: &str,
    field: &str,
    values: &[String],
    context: &str,
) -> Result<(), ProjectError> {
    if values.iter().any(|v| v.trim().is_empty()) {
        return Err(err_at_key(
            text,
            field,
            format!("{context}: '{field}' entries must not be empty"),
        ));
    }
    Ok(())
}

fn non_empty_scalar(
    text: &str,
    field: &str,
    value: Option<&String>,
    context: &str,
) -> Result<(), ProjectError> {
    if value.is_some_and(|v| v.trim().is_empty()) {
        return Err(err_at_key(
            text,
            field,
            format!("{context}: '{field}' must not be empty"),
        ));
    }
    Ok(())
}

fn validate_frames(text: &str, frames: &[FrameDef], context: &str) -> Result<(), ProjectError> {
    for frame in frames {
        let bad_label =
            frame.label.is_empty() || frame.label.chars().any(|c| c == ',' || c.is_whitespace());
        if bad_label {
            return Err(err_at_key(
                text,
                "frames",
                format!(
                    "{context}: frames label '{}' must be non-empty without commas or whitespace",
                    frame.label
                ),
            ));
        }
        // `FramesConfiguration.cfgFrame` (`FramesConfiguration.java:73-74`):
        // fewer than label+classname args is `BadFrameParameters`.
        if frame.classes.is_empty() {
            return Err(err_at_key(
                text,
                "frames",
                format!(
                    "{context}: frames entry '{}' must name at least one class",
                    frame.label
                ),
            ));
        }
        if frame
            .classes
            .iter()
            .any(|c| c.is_empty() || c.chars().any(|ch| ch == ',' || ch.is_whitespace()))
        {
            return Err(err_at_key(
                text,
                "frames",
                format!(
                    "{context}: frames entry '{}' class names must be non-empty without commas or whitespace",
                    frame.label
                ),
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
    let lists: [(&str, &[String]); 16] = [
        ("source-path", &opts.source_path),
        ("library-path", &opts.library_path),
        ("external-library-path", &opts.external_library_path),
        ("locale", &opts.locale),
        ("theme", &opts.theme),
        ("namespace", &opts.namespace),
        ("load-config", &opts.load_config),
        ("include-libraries", &opts.include_libraries),
        ("include-resource-bundles", &opts.include_resource_bundles),
        (
            "runtime-shared-library-path",
            &opts.runtime_shared_library_path,
        ),
        ("runtime-shared-libraries", &opts.runtime_shared_libraries),
        ("rsl-domain", &opts.rsl_domain),
        ("defines", &opts.defines),
        ("externs", &opts.externs),
        ("includes", &opts.includes),
        ("keep-as3-metadata", &opts.keep_as3_metadata),
    ];
    for (field, values) in lists {
        non_empty_list(text, field, values, context)?;
    }
    for (field, value) in [
        ("target-player", &opts.target_player),
        ("resource-bundle-list", &opts.resource_bundle_list),
        ("link-report", &opts.link_report),
        ("diagnostics-format", &opts.diagnostics_format),
        ("diagnostics-output", &opts.diagnostics_output),
    ] {
        non_empty_scalar(text, field, value.as_ref(), context)?;
    }
    if let Some(format) = &opts.diagnostics_format
        && !DIAGNOSTICS_FORMATS.contains(&format.as_str())
    {
        return Err(err_at_key(
            text,
            "diagnostics-format",
            format!(
                "{context}: 'diagnostics-format' must be one of text, json, sarif (got '{format}')"
            ),
        ));
    }
    if let Some(size) = &opts.default_size
        && size.len() != 2
    {
        return Err(err_at_key(
            text,
            "default-size",
            format!("{context}: 'default-size' must be [width, height]"),
        ));
    }
    if let Some(limits) = &opts.default_script_limits
        && limits.len() != 2
    {
        return Err(err_at_key(
            text,
            "default-script-limits",
            format!(
                "{context}: 'default-script-limits' must be [max-recursion-depth, max-execution-time]"
            ),
        ));
    }
    validate_frames(text, &opts.frames, context)
}

pub(crate) fn validate_file(text: &str, file: &ProjectFile) -> Result<(), ProjectError> {
    for (field, value) in [
        ("name", &file.project.name),
        ("flexlib", &file.project.flexlib),
        ("configname", &file.project.configname),
    ] {
        non_empty_scalar(text, field, value.as_ref(), "[project]")?;
    }
    validate_compiler(text, &file.compiler, "[compiler]")?;
    let mut names: Vec<&str> = Vec::new();
    let mut outputs: Vec<&str> = Vec::new();
    for target in &file.targets {
        if target.main.trim().is_empty() {
            return Err(err_at_key(
                text,
                "main",
                "[[target]]: 'main' must not be empty",
            ));
        }
        if target
            .output
            .as_deref()
            .is_some_and(|o| o.trim().is_empty())
        {
            return Err(err_at_key(
                text,
                "output",
                "[[target]]: 'output' must not be empty",
            ));
        }
        if let Some(name) = &target.name {
            if name.trim().is_empty() {
                return Err(err_at_key(
                    text,
                    "name",
                    "[[target]]: 'name' must not be empty",
                ));
            }
            if names.contains(&name.as_str()) {
                return Err(err_at_key(
                    text,
                    "name",
                    format!("duplicate target name '{name}'"),
                ));
            }
            names.push(name);
        }
        if let Some(output) = &target.output {
            if outputs.contains(&output.as_str()) {
                return Err(err_at_key(
                    text,
                    "output",
                    format!("duplicate target output '{output}'"),
                ));
            }
            outputs.push(output);
        }
        validate_compiler(text, &target.compiler, "[[target]] compiler")?;
    }
    Ok(())
}
