//! Flat TOML -> `ashworks.toml` (see `super`): group flat entries by
//! canonical variable (metadata aliases), resolve alias spellings
//! as the groups' accessors do, and emit `[project]`/`[compiler]`/
//! one `[[target]]`.

use std::collections::BTreeMap;

use super::schema::{Row, Shape, row_for_canonical};
use super::values::{
    bool_value, frames_flat, int64_value, jobs_value, pair_flat, str_value, string_list,
    uint_value, validate_pairs, validate_rsl,
};
use super::{ConversionError, ConvertedDocument, err, is_set, unsupported};
use crate::group::FieldMeta;

/// Flat entries grouped by canonical variable.
type Groups<'a> = BTreeMap<&'a str, Vec<Candidate<'a>>>;

/// One flat entry grouped under its canonical variable.
struct Candidate<'a> {
    /// Position in the caller's metadata slice (definition order).
    index: usize,
    /// Flat (serde/TOML) key of this spelling.
    toml: &'a str,
    /// The document value under that key.
    value: &'a toml::Value,
}

/// Alias preference: prefix-less spellings (no dot) before dotted
/// ones, definition order within a class — the resolved-accessor
/// order (`debug_value`, `source_path_values`, `define_values`).
/// The recorded-but-unread `-l` spelling is excluded before
/// grouping (see `convert`).
fn preference(candidate: &Candidate<'_>) -> (u8, usize) {
    (u8::from(candidate.toml.contains('.')), candidate.index)
}

fn sorted_candidates<'a>(candidates: &mut [&'a Candidate<'a>]) {
    candidates.sort_by_key(|candidate| preference(candidate));
}

/// Convert one candidate to its project value under `row`'s shape.
fn to_project(row: &Row, candidate: &Candidate<'_>) -> Result<toml::Value, ConversionError> {
    let var = row.canonical;
    let value = candidate.value;
    let converted = match row.shape {
        Shape::Bool => toml::Value::Boolean(bool_value(var, value)?),
        Shape::Str => toml::Value::String(str_value(var, value)?),
        Shape::StrList => {
            let entries = string_list(var, value)?;
            toml::Value::Array(
                entries
                    .into_iter()
                    .map(toml::Value::String)
                    .collect::<Vec<_>>(),
            )
        }
        Shape::Pairs => {
            let entries = string_list(var, value)?;
            validate_pairs(var, &entries)?;
            toml::Value::Array(
                entries
                    .into_iter()
                    .map(toml::Value::String)
                    .collect::<Vec<_>>(),
            )
        }
        Shape::RslList => {
            let entries = string_list(var, value)?;
            validate_rsl(&entries)?;
            toml::Value::Array(
                entries
                    .into_iter()
                    .map(toml::Value::String)
                    .collect::<Vec<_>>(),
            )
        }
        Shape::UInt => toml::Value::Integer(i64::from(uint_value(var, value)?)),
        Shape::Int => toml::Value::Integer(int64_value(var, value)?),
        Shape::Pair => {
            let pair = pair_flat(var, value)?;
            toml::Value::Array(
                pair.iter()
                    .map(|number| toml::Value::Integer(*number))
                    .collect(),
            )
        }
        Shape::Jobs => toml::Value::String(jobs_value(var, value)?),
        Shape::Frames => toml::Value::Array(frames_flat(value)?),
    };
    Ok(converted)
}

/// Fold one canonical variable's candidates into its project value:
/// lists concatenate in preference order; scalars keep the first
/// spelling and warn (lossily) on a differing later spelling.
/// `locale` is the `split_multi` exception: the prefix-less
/// spelling wins outright and a set dotted spelling warns.
fn fold<'a>(
    row: &Row,
    mut candidates: Vec<&'a Candidate<'a>>,
    warnings: &mut Vec<String>,
) -> Result<Option<toml::Value>, ConversionError> {
    sorted_candidates(&mut candidates);
    if row.canonical == "compiler.locale" {
        return fold_locale(row, &candidates, warnings);
    }
    if row.shape.is_list() {
        let mut merged: Vec<toml::Value> = Vec::new();
        for candidate in candidates {
            if let toml::Value::Array(items) = to_project(row, candidate)? {
                merged.extend(items);
            }
        }
        return Ok((!merged.is_empty()).then_some(toml::Value::Array(merged)));
    }
    let mut kept: Option<(toml::Value, &str)> = None;
    for candidate in candidates {
        let converted = to_project(row, candidate)?;
        match &kept {
            None => kept = Some((converted, candidate.toml)),
            Some((value, kept_toml)) if *value != converted => {
                warnings.push(format!(
                    "Warning: configuration variable '{}' was set via multiple spellings \
                     ('{}', '{}'); the '{}' value was kept and the '{}' value was omitted",
                    row.canonical, kept_toml, candidate.toml, kept_toml, candidate.toml
                ));
            }
            Some(_) => {}
        }
    }
    Ok(kept.map(|(value, _)| value))
}

fn fold_locale(
    row: &Row,
    candidates: &[&Candidate<'_>],
    warnings: &mut Vec<String>,
) -> Result<Option<toml::Value>, ConversionError> {
    let mut lists: Vec<(Vec<String>, &str)> = Vec::new();
    for candidate in candidates {
        lists.push((string_list(row.canonical, candidate.value)?, candidate.toml));
    }
    let Some((first, first_toml)) = lists.first() else {
        return Ok(None);
    };
    if !first.is_empty() {
        for (dropped, dropped_toml) in lists.iter().skip(1) {
            if !dropped.is_empty() {
                warnings.push(format!(
                    "Warning: configuration variable 'compiler.locale' was set via both \
                     '{first_toml}' and '{dropped_toml}'; the '{first_toml}' values were \
                     kept and the '{dropped_toml}' values were omitted"
                ));
            }
        }
        return Ok(Some(toml::Value::Array(
            first.iter().cloned().map(toml::Value::String).collect(),
        )));
    }
    for (entries, _) in lists.iter().skip(1) {
        if !entries.is_empty() {
            return Ok(Some(toml::Value::Array(
                entries.iter().cloned().map(toml::Value::String).collect(),
            )));
        }
    }
    Ok(None)
}

/// Scan the flat table into per-canonical candidate groups (plus
/// the raw `file-spec` list): unknown set keys warn here, `-l`
/// warns and drops here, everything else groups by canonical.
fn scan<'a>(
    table: &'a toml::Table,
    meta: &[FieldMeta],
    warnings: &mut Vec<String>,
) -> Result<(Groups<'a>, Vec<String>), ConversionError> {
    // Flat key -> metadata (skip fields have no serde entry).
    let by_toml: BTreeMap<&str, (usize, &FieldMeta)> = meta
        .iter()
        .enumerate()
        .filter(|(_, entry)| !entry.skip)
        .map(|(index, entry)| (entry.toml, (index, entry)))
        .collect();
    let mut groups: BTreeMap<&str, Vec<Candidate<'_>>> = BTreeMap::new();
    let mut file_specs: Vec<String> = Vec::new();
    let mut keys: Vec<&String> = table.keys().collect();
    keys.sort();
    for key in keys {
        let value = &table[key];
        if key == "file-spec" {
            // Flat serde always emits the (possibly empty) list;
            // empty means no target source, exactly as absent.
            file_specs = string_list("file-spec", value)?;
            continue;
        }
        let Some((index, entry)) = by_toml.get(key.as_str()) else {
            if is_set(value) {
                warnings.push(unsupported(key, "ashworks.toml"));
            }
            continue;
        };
        // `-l` (`toml = "l"`): recorded but unread by the driver
        // (staging reads the long spelling only), so carrying its
        // entries into the effective project `library-path` would
        // change behavior; omit with a warning, as the XML
        // converter omits what it cannot represent.
        if entry.toml == "l" && entry.canonical == "compiler.library-path" {
            if is_set(value) {
                warnings.push(
                    "Warning: configuration variable 'compiler.library-path' via '-l' is \
                     recorded but unread and was omitted"
                        .to_string(),
                );
            }
            continue;
        }
        groups.entry(entry.canonical).or_default().push(Candidate {
            index: *index,
            toml: entry.toml,
            value,
        });
    }
    Ok((groups, file_specs))
}

fn first_candidate<'a>(candidates: &'a [Candidate<'a>]) -> Option<&'a Candidate<'a>> {
    let mut refs: Vec<&Candidate<'_>> = candidates.iter().collect();
    sorted_candidates(&mut refs);
    refs.first().copied()
}

/// Emit grouped variables into the `[project]`/`[compiler]`
/// tables; returns the target-bound `output`, when set.
fn emit(
    groups: Groups<'_>,
    project: &mut toml::Table,
    compiler: &mut toml::Table,
    warnings: &mut Vec<String>,
) -> Result<Option<String>, ConversionError> {
    let mut output: Option<String> = None;
    for (canonical, candidates) in groups {
        if canonical == "output" {
            if let Some(candidate) = first_candidate(&candidates) {
                output = Some(str_value("output", candidate.value)?);
            }
            continue;
        }
        if canonical == "flexlib" {
            if let Some(candidate) = first_candidate(&candidates) {
                let mut section = toml::Table::new();
                section.insert(
                    "flexlib".to_string(),
                    toml::Value::String(str_value("flexlib", candidate.value)?),
                );
                project.insert("project".to_string(), toml::Value::Table(section));
            }
            continue;
        }
        match row_for_canonical(canonical) {
            Some(row) => {
                let refs: Vec<&Candidate<'_>> = candidates.iter().collect();
                if let Some(value) = fold(row, refs, warnings)? {
                    compiler.insert(row.key.to_string(), value);
                }
            }
            None => {
                if candidates.iter().any(|c| is_set(c.value)) {
                    warnings.push(unsupported(canonical, "ashworks.toml"));
                }
            }
        }
    }
    Ok(output)
}

/// Attach `[compiler]` and (when determined) the single
/// `[[target]]`; mirrors the XML converter (`convert.rs`): a
/// single file-spec supplies `main`, several warn and omit,
/// `output` without a target warns and omits.
fn attach(
    project: &mut toml::Table,
    compiler: toml::Table,
    file_specs: &[String],
    output: Option<String>,
    warnings: &mut Vec<String>,
) {
    if !compiler.is_empty() {
        project.insert("compiler".to_string(), toml::Value::Table(compiler));
    }
    let main = match file_specs.len() {
        1 => Some(file_specs[0].clone()),
        n => {
            if n > 1 {
                warnings.push(format!(
                    "Warning: configuration variable 'file-spec' with {n} entries is not \
                     representable as a single converted [[target]] and was omitted; \
                     add [[target]] entries by hand"
                ));
            }
            None
        }
    };
    if output.is_some() && main.is_none() {
        warnings.push(
            "Warning: configuration variable 'output' has no [[target]] to attach to \
             (no single file-spec entry) and was omitted"
                .to_string(),
        );
    }
    if let Some(main) = main {
        let mut target = toml::Table::new();
        target.insert("main".to_string(), toml::Value::String(main));
        if let Some(output) = output {
            target.insert("output".to_string(), toml::Value::String(output));
        }
        project.insert(
            "target".to_string(),
            toml::Value::Array(vec![toml::Value::Table(target)]),
        );
    }
}

pub(super) fn convert(
    flat: &toml::Value,
    meta: &[FieldMeta],
) -> Result<ConvertedDocument, ConversionError> {
    let toml::Value::Table(table) = flat else {
        return Err(err("flat TOML document must be a table".to_string()));
    };
    let mut warnings: Vec<String> = Vec::new();
    let (groups, file_specs) = scan(table, meta, &mut warnings)?;
    let mut project = toml::Table::new();
    let mut compiler = toml::Table::new();
    let output = emit(groups, &mut project, &mut compiler, &mut warnings)?;
    attach(&mut project, compiler, &file_specs, output, &mut warnings);
    Ok(ConvertedDocument {
        value: toml::Value::Table(project),
        warnings,
    })
}
