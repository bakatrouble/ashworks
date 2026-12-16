//! Input selection, extraction and dependency closure.
//!
//! Mirrors the reference phases (`AsDocAPI.java:236-331`):
//! `-doc-sources` files are documented directly; `-doc-classes`
//! names resolve through `SourceList`/`SourcePath.findSource`
//! (`SwcAPI.setupClasses`) and abort with `could not find source for
//! class …` when absent; `-doc-namespaces` URIs resolve through
//! `-namespace` manifest mappings (`SwcAPI.setupNamespaceComponents`)
//! and abort with `unknown namespace` / `could not find source for
//! class … in namespace …`. Unless `-exclude-dependencies` is set,
//! sources reachable from the documented declarations through
//! `-source-path` are pulled in and documented too (probe: only
//! `Sub.as` + source-path documents `Base`).
//!
//! The closure is a bounded approximation of ASC's compile unit set:
//! it follows extends/implements, member/parameter types and `new`
//! initializers through same-package, explicit-import and wildcard
//! import lookups; casts, method-body references and player/SWC
//! types are not followed (documented gaps).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use crate::args::AsdocArgs;
use crate::discover;
use crate::model::{Document, TypeDef};
use crate::resolve::referenced_names;

/// Successful selection/extraction result.
#[derive(Debug, Default)]
pub struct Selection {
    pub document: Document,
    /// Source parse diagnostics (skipped file, exit 1).
    pub diagnostics: Vec<String>,
    /// Reference `NotFound` warnings (`Warning: The following …`).
    pub warnings: Vec<String>,
}

/// Fatal selection failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectFailure {
    /// Compile-time error (`Error: …`, no banner/suffix).
    Compile(String),
    /// Configuration-shaped error (banner + suffix).
    Config(String),
}

/// Select and extract every documented source for `args`.
pub fn collect(
    args: &AsdocArgs,
    namespace_map: &BTreeMap<String, String>,
) -> Result<Selection, SelectFailure> {
    let mut selection = Selection::default();
    let (explicit_files, io_errors) =
        discover::collect_files(&args.doc_sources, &args.exclude_sources);
    selection.diagnostics.extend(io_errors);
    let mut selected: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    for file in &explicit_files {
        push_file(&mut selected, &mut seen, file);
    }
    for raw in &args.doc_classes {
        match discover::resolve_class_source(raw, &args.source_path, &explicit_files) {
            Some(path) => push_file(&mut selected, &mut seen, &path),
            None => return Err(missing_class_error(raw)),
        }
    }
    for ns in &args.doc_namespaces {
        let Some(manifest) = namespace_map.get(ns) else {
            return Err(SelectFailure::Config(format!(
                "Error: unknown namespace '{ns}'"
            )));
        };
        let classes = crate::manifest::manifest_classes(manifest).map_err(SelectFailure::Config)?;
        for class in classes {
            match discover::resolve_class_source(&class, &args.source_path, &explicit_files) {
                Some(path) => push_file(&mut selected, &mut seen, &path),
                None if args.include_all_for_asdoc => {}
                None => {
                    return Err(SelectFailure::Compile(format!(
                        "Error: could not find source for class {} in namespace {ns}.",
                        crate::resolve::colon_form(&class)
                    )));
                }
            }
        }
    }
    // `doc-sources` explicit files + resolved class files are all
    // initial roots; the dependency closure follows unless excluded.
    let mut queue: Vec<PathBuf> = selected.clone();
    let mut parsed: HashSet<PathBuf> = HashSet::new();
    let mut parts: Vec<Document> = Vec::new();
    while let Some(path) = queue.pop() {
        if !parsed.insert(path.clone()) {
            continue;
        }
        match crate::parse_file(&path) {
            Ok(part) => {
                if !args.exclude_dependencies {
                    enqueue_dependencies(&part, &args.source_path, &mut parsed, &mut queue);
                }
                parts.push(part);
            }
            Err(line) => selection.diagnostics.push(line),
        }
    }
    for part in parts {
        selection.document.absorb(part);
    }
    crate::inherit::resolve_all(&mut selection.document);
    apply_exclusions_and_descriptions(args, &mut selection);
    Ok(selection)
}

fn push_file(selected: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>, file: &Path) {
    let path = file.to_path_buf();
    if seen.insert(path.clone()) {
        selected.push(path);
    }
}

fn missing_class_error(raw: &str) -> SelectFailure {
    if discover::is_file_style_class(raw) {
        SelectFailure::Compile(format!(
            "Error: could not find source for class {raw}.  A class name should be given and not the file location."
        ))
    } else {
        SelectFailure::Compile(format!("Error: could not find source for class {raw}."))
    }
}

fn enqueue_dependencies(
    part: &Document,
    source_roots: &[String],
    parsed: &mut HashSet<PathBuf>,
    queue: &mut Vec<PathBuf>,
) {
    for pkg in &part.packages {
        for ty in &pkg.types {
            for ref_name in referenced_names(ty) {
                for candidate in reference_candidates(ty, &ref_name) {
                    if let Some(path) = discover::find_type_file(&candidate, source_roots)
                        && !parsed.contains(&path)
                    {
                        queue.push(path);
                    }
                }
            }
        }
    }
}

/// Candidate dotted names for a reference token under `owner`'s
/// package and imports.
fn reference_candidates(owner: &TypeDef, token: &str) -> Vec<String> {
    let cleaned = token.replace(':', ".");
    let cleaned = cleaned.trim_matches('.');
    if cleaned.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    if cleaned.contains('.') {
        out.push(cleaned.to_string());
        return out;
    }
    if owner.package.is_empty() {
        out.push(cleaned.to_string());
    } else {
        out.push(format!("{}.{}", owner.package, cleaned));
    }
    for import in &owner.imports {
        if let Some(prefix) = import.strip_suffix(".*") {
            out.push(format!("{prefix}.{cleaned}"));
        } else if import.rsplit('.').next() == Some(cleaned) {
            out.push(import.clone());
        }
    }
    out
}

/// Apply `-exclude-classes` (dotted names as in the reference),
/// `[ExcludeClass]` metadata, package description overrides, and
/// collect the reference `NotFound` warnings for unused names.
fn apply_exclusions_and_descriptions(args: &AsdocArgs, selection: &mut Selection) {
    let original_classes: HashSet<String> = selection
        .document
        .packages
        .iter()
        .flat_map(|pkg| pkg.types.iter().map(TypeDef::dotted))
        .collect();
    let original_packages: HashSet<String> = selection
        .document
        .packages
        .iter()
        .map(|pkg| pkg.name.clone())
        .collect();
    let mut remove: HashSet<String> = HashSet::new();
    let mut unmatched_exclude: Vec<String> = Vec::new();
    for raw in &args.exclude_classes {
        if original_classes.contains(raw) {
            remove.insert(raw.clone());
        } else {
            unmatched_exclude.push(raw.clone());
        }
    }
    for pkg in &mut selection.document.packages {
        pkg.types.retain(|ty| {
            !remove.contains(&ty.dotted()) && !ty.metadata.iter().any(|m| m.name == "ExcludeClass")
        });
    }
    selection.document.packages.retain(|pkg| {
        !pkg.types.is_empty() || !pkg.members.is_empty() || !pkg.namespaces.is_empty()
    });
    let descriptions = args.package_descriptions();
    let mut unmatched_packages: Vec<String> = Vec::new();
    for (name, desc) in descriptions {
        if original_packages.contains(&name) {
            if let Some(pkg) = selection
                .document
                .packages
                .iter_mut()
                .find(|p| p.name == name)
            {
                pkg.description_override = Some(desc);
            }
        } else {
            unmatched_packages.push(name);
        }
    }
    if !args.warnings_enabled() {
        return;
    }
    if !unmatched_exclude.is_empty() {
        let names = joined_property_names(&unmatched_exclude);
        selection.warnings.push(format!(
            "The following exclude-classes could not be found: {names}"
        ));
    }
    if !unmatched_packages.is_empty() {
        let names = joined_property_names(&unmatched_packages);
        selection.warnings.push(format!(
            "The following packages could not be found: {names}"
        ));
    }
}

/// Reference `NotFound` names: each entry contributes a leading space.
fn joined_property_names(names: &[String]) -> String {
    let mut out = String::new();
    for name in names {
        out.push(' ');
        out.push_str(name);
    }
    out
}
