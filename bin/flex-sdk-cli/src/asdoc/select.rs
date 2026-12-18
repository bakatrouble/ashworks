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
//! Compilation is staged like the reference batch workflow
//! (`CompilerAPI.java:252-359,3044-3055`, probed): parse, then the
//! externally-visible-definition count check, then unresolved
//! references in header, signature, literal-signature (barriers),
//! field and body order (field errors do not suppress body errors).
//! Exit code is the error count (`ASDoc.java:52-56`); the closure
//! is always parsed (`-exclude-dependencies` only limits docs).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use crate::asdoc::args::AsdocArgs;
use crate::asdoc::discover::{self, DiscoverError};
use crate::asdoc::model::{Document, TypeDef};
use crate::asdoc::resolve::referenced_names;
use crate::asdoc::stages::{FileResult, check_stages};
use crate::asdoc::surface;

/// Successful selection/extraction result.
#[derive(Debug, Default)]
pub struct Selection {
    pub document: Document,
    /// Reference `NotFound` warnings (`Warning: The following …`).
    pub warnings: Vec<String>,
    /// Formatted ASC lint warning blocks (`lint` module),
    /// printed before `warnings` and never affecting exit.
    pub lint_warnings: Vec<String>,
}

/// Fatal selection failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectFailure {
    /// Compile-time error (`Error: …`, no banner/suffix).
    Compile(String),
    /// Configuration-shaped error (banner + suffix).
    Config(String),
    /// Staged compilation errors (formatted `ConsoleLogger` blocks,
    /// no trailing blank line per block); exit code is the error
    /// count. `warnings` are lint blocks for error-free units,
    /// printed after the errors (empty on barrier-stage aborts).
    CompileAborted {
        blocks: Vec<String>,
        warnings: Vec<String>,
    },
}

/// Select and extract every documented source for `args`.
pub fn collect<S: std::hash::BuildHasher>(
    args: &AsdocArgs,
    namespace_map: &BTreeMap<String, String>,
    swc_classes: &HashSet<String, S>,
    swc_tables: &flex_swc::LibraryMemberTables,
) -> Result<Selection, SelectFailure> {
    let (explicit_files, io_errors) =
        discover::collect_files(&args.doc_sources, &args.exclude_sources);
    if let Some(error) = io_errors.first() {
        return Err(match error {
            DiscoverError::Missing(path) => {
                SelectFailure::Config(format!("Error: unable to open '{}'", path.display()))
            }
            DiscoverError::Unsupported(path) => {
                SelectFailure::Compile(format!("Error: Unsupported file type: {}", path.display()))
            }
        });
    }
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
        let classes =
            crate::asdoc::manifest::manifest_classes(manifest).map_err(SelectFailure::Config)?;
        for class in classes {
            match discover::resolve_class_source(&class, &args.source_path, &explicit_files) {
                Some(path) => push_file(&mut selected, &mut seen, &path),
                None if args.include_all_for_asdoc => {}
                None => {
                    return Err(SelectFailure::Compile(format!(
                        "Error: could not find source for class {} in namespace {ns}.",
                        crate::asdoc::resolve::colon_form(&class)
                    )));
                }
            }
        }
    }
    // Parse the full closure level-synchronously in discovery
    // order (roots first, then dependencies as discovered).
    // Dependencies are parsed even under `-exclude-dependencies`
    // (compilation still needs them); that flag only limits
    // documentation below.
    //
    // Equivalence with the serial FIFO walk: a serial walk
    // appends each node's deps (in deps order, deduped against
    // `seen` at append time) before processing any later node,
    // so level k+1 is exactly the not-yet-seen deps of level k
    // in level-k order. Parsing a whole level in parallel
    // (indexed, order-preserving) and then appending its deps
    // serially in the same order therefore yields the identical
    // `results` sequence.
    let pool = crate::asdoc::parpool::ParPool::new();
    let mut frontier: Vec<(PathBuf, bool)> =
        selected.iter().map(|path| (path.clone(), true)).collect();
    let mut results: Vec<FileResult> = Vec::new();
    while !frontier.is_empty() {
        let parsed: Vec<(FileResult, Vec<PathBuf>)> = pool.map(&frontier, |(path, root)| {
            parse_rooted(path, *root, &args.source_path)
        });
        let mut next: Vec<(PathBuf, bool)> = Vec::new();
        for (result, deps) in parsed {
            results.push(result);
            for dep in deps {
                if seen.insert(dep.clone()) {
                    next.push((dep, false));
                }
            }
        }
        frontier = next;
    }
    let lint_warnings = check_stages(args, &mut results, swc_classes, swc_tables)?;
    let mut selection = Selection {
        lint_warnings,
        ..Selection::default()
    };
    for result in &results {
        if args.exclude_dependencies && !result.root {
            continue;
        }
        if let Some(part) = &result.part {
            selection.document.absorb(part.clone());
        }
    }
    crate::asdoc::inherit::resolve_all(&mut selection.document);
    apply_exclusions_and_descriptions(args, &mut selection);
    Ok(selection)
}

/// Parse one closure node and compute its dependency files.
/// Pure (reads only `path` and `source_roots`), so a whole BFS
/// frontier level can run it concurrently; the caller appends
/// the returned deps serially in frontier order.
fn parse_rooted(path: &Path, root: bool, source_roots: &[String]) -> (FileResult, Vec<PathBuf>) {
    let parsed = crate::asdoc::parse_file(path);
    let deps = if parsed.blocks.is_empty()
        && let Some(part) = &parsed.document
    {
        dependency_paths(part, parsed.surface.as_ref(), source_roots)
    } else {
        Vec::new()
    };
    let is_mxml = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mxml"));
    (
        FileResult {
            path: path.to_path_buf(),
            part: parsed.document,
            surface: parsed.surface,
            src: parsed.src,
            blocks: parsed.blocks,
            root,
            is_mxml,
        },
        deps,
    )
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

/// Source files referenced by `part`'s declaration surface and
/// by its compile-surface references (types, body references,
/// static receivers) that exist under the `-source-path` roots.
fn dependency_paths(
    part: &Document,
    surface: Option<&surface::Surface>,
    source_roots: &[String],
) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let push_candidate = |candidate: &str, paths: &mut Vec<PathBuf>| {
        if let Some(path) = discover::find_type_file(candidate, source_roots)
            && !paths.contains(&path)
        {
            paths.push(path);
        }
    };
    for pkg in &part.packages {
        for ty in &pkg.types {
            for ref_name in referenced_names(ty) {
                for candidate in reference_candidates(ty, &ref_name) {
                    push_candidate(&candidate, &mut paths);
                }
            }
        }
    }
    if let Some(surface) = surface {
        for reference in &surface.refs {
            if reference.allow_file {
                for candidate in &reference.candidates {
                    push_candidate(candidate, &mut paths);
                }
            }
        }
    }
    paths
}

/// Candidate dotted names for a reference token under `owner`'s
/// package and imports.
fn reference_candidates(owner: &TypeDef, token: &str) -> Vec<String> {
    crate::asdoc::resolve::candidates_for(&owner.package, &owner.imports, token)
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
