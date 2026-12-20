//! `ashworks.toml` -> flat TOML (see `super`): `[project]` flexlib,
//! `[compiler]` onto preferred flat spellings, and one folded
//! `[[target]]` (`file-spec`/`output`, compiler merged over).

use super::schema::{Row, Shape, preferred_flat_key, row_for_key};
use super::values::{
    bool_value, frames_project, int64_value, jobs_value, pair_project, str_value, string_list,
    uint_value, validate_pairs, validate_rsl,
};
use super::{ConversionError, ConvertedDocument, err, raw_of, unsupported};
use crate::group::FieldMeta;

/// Convert one project value to its flat value under `row`'s shape.
fn to_flat(
    row: &Row,
    value: &toml::Value,
    warnings: &mut Vec<String>,
) -> Result<toml::Value, ConversionError> {
    let var = row.canonical;
    let converted = match row.shape {
        Shape::Bool => toml::Value::Boolean(bool_value(var, value)?),
        Shape::Str => toml::Value::String(str_value(var, value)?),
        Shape::StrList => toml::Value::Array(
            string_list(var, value)?
                .into_iter()
                .map(toml::Value::String)
                .collect(),
        ),
        Shape::Pairs => {
            let entries = string_list(var, value)?;
            validate_pairs(var, &entries)?;
            toml::Value::Array(entries.into_iter().map(toml::Value::String).collect())
        }
        Shape::RslList => {
            let entries = string_list(var, value)?;
            validate_rsl(&entries)?;
            toml::Value::Array(entries.into_iter().map(toml::Value::String).collect())
        }
        Shape::UInt => toml::Value::String(uint_value(var, value)?.to_string()),
        Shape::Int => toml::Value::String(int64_value(var, value)?.to_string()),
        Shape::Pair => {
            let pair = pair_project(var, row.pair_hint, value)?;
            toml::Value::Array(
                pair.iter()
                    .map(|number| toml::Value::String(number.to_string()))
                    .collect(),
            )
        }
        Shape::Jobs => toml::Value::String(jobs_value(var, value)?),
        Shape::Frames => toml::Value::Array(
            frames_project(value, warnings)?
                .into_iter()
                .map(toml::Value::String)
                .collect(),
        ),
    };
    Ok(converted)
}

/// Convert a `[compiler]`-shaped table into flat entries.
/// `overlay` (a target's compiler over `[compiler]`) appends list
/// values and replaces scalars, mirroring
/// `cli/project/resolve.rs::merge_compiler`.
fn convert_compiler(
    table: &toml::Table,
    meta: &[FieldMeta],
    out: &mut toml::Table,
    warnings: &mut Vec<String>,
    overlay: bool,
) -> Result<(), ConversionError> {
    let mut keys: Vec<&String> = table.keys().collect();
    keys.sort();
    for key in keys {
        let value = &table[key];
        let Some(row) = row_for_key(key) else {
            warnings.push(unsupported(key, "flat TOML"));
            continue;
        };
        let flat_key = preferred_flat_key(row, meta);
        let converted = to_flat(row, value, warnings)?;
        if overlay
            && row.shape.is_list()
            && let Some(toml::Value::Array(existing)) = out.get_mut(&flat_key)
            && let toml::Value::Array(incoming) = converted
        {
            existing.extend(incoming);
            continue;
        }
        out.insert(flat_key, converted);
    }
    Ok(())
}

fn as_table<'a>(var: &str, value: &'a toml::Value) -> Result<&'a toml::Table, ConversionError> {
    value.as_table().ok_or_else(|| {
        err(format!(
            "configuration variable '{var}' requires a table, got '{}'",
            raw_of(value)
        ))
    })
}

/// Preferred flat key for a bare canonical with no row (`flexlib`,
/// `output`): the metadata spelling equal to the canonical name,
/// else the first registered spelling, else the canonical name.
fn bare_flat_key(canonical: &str, meta: &[FieldMeta]) -> String {
    for entry in meta {
        if entry.canonical == canonical && !entry.skip && entry.toml == canonical {
            return entry.toml.to_string();
        }
    }
    for entry in meta {
        if entry.canonical == canonical && !entry.skip {
            return entry.toml.to_string();
        }
    }
    canonical.to_string()
}

pub(super) fn convert(
    project_doc: &toml::Value,
    meta: &[FieldMeta],
) -> Result<ConvertedDocument, ConversionError> {
    let toml::Value::Table(root) = project_doc else {
        return Err(err("ashworks.toml document must be a table".to_string()));
    };
    let mut warnings: Vec<String> = Vec::new();
    let mut flat = toml::Table::new();
    let mut section_keys: Vec<&String> = root.keys().collect();
    section_keys.sort();
    for key in &section_keys {
        if !matches!(key.as_str(), "project" | "compiler" | "target") {
            warnings.push(unsupported(key, "flat TOML"));
        }
    }
    if let Some(section) = root.get("project") {
        let table = as_table("project", section)?;
        let mut keys: Vec<&String> = table.keys().collect();
        keys.sort();
        for key in keys {
            match key.as_str() {
                "flexlib" => {
                    let value = str_value("flexlib", &table[key])?;
                    flat.insert(bare_flat_key("flexlib", meta), toml::Value::String(value));
                }
                other => warnings.push(unsupported(&format!("project.{other}"), "flat TOML")),
            }
        }
    }
    if let Some(section) = root.get("compiler") {
        let table = as_table("compiler", section)?;
        convert_compiler(table, meta, &mut flat, &mut warnings, false)?;
    }
    if let Some(section) = root.get("target") {
        let toml::Value::Array(targets) = section else {
            return Err(err(format!(
                "configuration variable 'target' requires a list of targets, got '{}'",
                raw_of(section)
            )));
        };
        if targets.len() > 1 {
            warnings.push(format!(
                "Warning: configuration variable 'target' with {} entries is not \
                 representable in flat TOML; targets beyond the first were omitted",
                targets.len()
            ));
        }
        if let Some(target_value) = targets.first() {
            convert_target(target_value, meta, &mut flat, &mut warnings)?;
        }
    }
    Ok(ConvertedDocument {
        value: toml::Value::Table(flat),
        warnings,
    })
}

fn convert_target(
    target_value: &toml::Value,
    meta: &[FieldMeta],
    flat: &mut toml::Table,
    warnings: &mut Vec<String>,
) -> Result<(), ConversionError> {
    let table = as_table("target", target_value)?;
    let mut keys: Vec<&String> = table.keys().collect();
    keys.sort();
    for key in &keys {
        match key.as_str() {
            "name" | "kind" | "main" | "output" | "compiler" => {}
            other => warnings.push(unsupported(&format!("target.{other}"), "flat TOML")),
        }
    }
    if table.contains_key("name") {
        warnings.push(unsupported("target.name", "flat TOML"));
    }
    if let Some(kind) = table.get("kind") {
        match kind {
            toml::Value::String(value) if value == "application" => {}
            toml::Value::String(value) if value == "library" => {
                warnings.push(
                    "Warning: unsupported configuration variable 'target.kind' with value \
                     'library' is not representable in flat TOML and was omitted"
                        .to_string(),
                );
            }
            other => {
                return Err(err(format!(
                    "configuration variable 'target.kind' requires 'application' or \
                     'library', got '{}'",
                    raw_of(other)
                )));
            }
        }
    }
    let main = table
        .get("main")
        .map(|value| str_value("target.main", value))
        .transpose()?
        .ok_or_else(|| {
            err("configuration variable 'target.main' requires a value, got ''".to_string())
        })?;
    flat.insert(
        "file-spec".to_string(),
        toml::Value::Array(vec![toml::Value::String(main)]),
    );
    if let Some(output) = table.get("output") {
        let value = str_value("output", output)?;
        flat.insert(bare_flat_key("output", meta), toml::Value::String(value));
    }
    if let Some(section) = table.get("compiler") {
        let compiler = as_table("target.compiler", section)?;
        convert_compiler(compiler, meta, flat, warnings, true)?;
    }
    Ok(())
}
