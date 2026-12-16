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

use crate::args::AsdocArgs;
use crate::discover::{self, DiscoverError};
use crate::model::{Document, TypeDef};
use crate::resolve::referenced_names;
use crate::surface::{self, RefStage};
use crate::universe::Universe;

/// Successful selection/extraction result.
#[derive(Debug, Default)]
pub struct Selection {
    pub document: Document,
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
    /// Staged compilation errors (formatted `ConsoleLogger` blocks,
    /// no trailing blank line per block); exit code is the count.
    CompileAborted(Vec<String>),
}

/// One parsed unit in the compilation closure.
struct FileResult {
    path: PathBuf,
    part: Option<Document>,
    surface: Option<surface::Surface>,
    src: String,
    /// Parse/read error blocks (stage 1).
    blocks: Vec<String>,
    root: bool,
    is_mxml: bool,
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
    // Parse the full closure in discovery order (roots first, then
    // dependencies as discovered). Dependencies are parsed even
    // under `-exclude-dependencies` (compilation still needs them);
    // that flag only limits documentation below.
    let mut queue: Vec<(PathBuf, bool)> =
        selected.iter().map(|path| (path.clone(), true)).collect();
    let mut results: Vec<FileResult> = Vec::new();
    let mut cursor = 0;
    while cursor < queue.len() {
        let (path, root) = queue[cursor].clone();
        cursor += 1;
        let parsed = crate::parse_file(&path);
        let mut deps = Vec::new();
        if parsed.blocks.is_empty()
            && let Some(part) = &parsed.document
        {
            deps = dependency_paths(part, parsed.surface.as_ref(), &args.source_path);
        }
        let is_mxml = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mxml"));
        results.push(FileResult {
            path: path.clone(),
            part: parsed.document,
            surface: parsed.surface,
            src: parsed.src,
            blocks: parsed.blocks,
            root,
            is_mxml,
        });
        for dep in deps {
            if seen.insert(dep.clone()) {
                queue.push((dep, false));
            }
        }
    }
    check_stages(args, &results, swc_classes, swc_tables)?;
    let mut selection = Selection::default();
    for result in &results {
        if args.exclude_dependencies && !result.root {
            continue;
        }
        if let Some(part) = &result.part {
            selection.document.absorb(part.clone());
        }
    }
    crate::inherit::resolve_all(&mut selection.document);
    apply_exclusions_and_descriptions(args, &mut selection);
    Ok(selection)
}

/// Staged compile checks (see module docs): parse blocks, then the
/// definition-count rule, then unresolved references in
/// header/signature/literal-signature (barriers), field and body
/// order. The first failing barrier stage aborts.
fn check_stages<S: std::hash::BuildHasher>(
    args: &AsdocArgs,
    results: &[FileResult],
    swc_classes: &HashSet<String, S>,
    swc_tables: &flex_swc::LibraryMemberTables,
) -> Result<(), SelectFailure> {
    let parse_blocks: Vec<String> = results
        .iter()
        .flat_map(|result| result.blocks.iter().cloned())
        .collect();
    if !parse_blocks.is_empty() {
        return Err(SelectFailure::CompileAborted(parse_blocks));
    }
    let mut blocks = Vec::new();
    for result in results {
        let Some(surface) = &result.surface else {
            continue;
        };
        if result.is_mxml || !discover::is_source_owned(&result.path, &args.source_path) {
            continue;
        }
        let path = result.path.display().to_string();
        match surface.definitions.len() {
            0 => blocks.push(crate::diag::file_error_block(
                &path,
                "A file found in a source-path must have an externally visible definition. \
                 If a definition in the file is meant to be externally visible, \
                 please put the definition in a package.",
            )),
            1 => {}
            _ => blocks.push(crate::diag::file_error_block(
                &path,
                &format!(
                    "A file found in a source-path can not have more than one externally \
                     visible definition. {}",
                    surface.definitions.join(";")
                ),
            )),
        }
    }
    if !blocks.is_empty() {
        return Err(SelectFailure::CompileAborted(blocks));
    }
    let documents: Vec<&Document> = results
        .iter()
        .filter_map(|result| result.part.as_ref())
        .collect();
    let mut universe =
        crate::universe::Universe::build(&documents, swc_classes, &args.source_path, swc_tables);
    for stage in [RefStage::Header, RefStage::Signature, RefStage::LiteralSig] {
        let blocks = collect_stage(stage, results, &mut universe);
        if !blocks.is_empty() {
            return Err(SelectFailure::CompileAborted(blocks));
        }
    }
    // Field errors do not suppress body errors (probed); both
    // stages report, field blocks first.
    let mut blocks = collect_stage(RefStage::Field, results, &mut universe);
    blocks.extend(collect_stage(RefStage::Body, results, &mut universe));
    if blocks.is_empty() {
        Ok(())
    } else {
        Err(SelectFailure::CompileAborted(blocks))
    }
}

/// Render one stage's diagnostics across all units.
fn collect_stage<S: std::hash::BuildHasher>(
    stage: RefStage,
    results: &[FileResult],
    universe: &mut Universe<'_, S>,
) -> Vec<String> {
    let mut blocks = Vec::new();
    for result in results {
        let Some(surface) = &result.surface else {
            continue;
        };
        let path = result.path.display().to_string();
        for reference in surface.refs.iter().filter(|r| r.stage == stage) {
            let diagnostics = crate::universe::resolve_reference(reference, universe);
            for _ in 0..reference.repeat {
                for (offset, body) in &diagnostics {
                    blocks.push(if result.is_mxml {
                        crate::diag::error_block_mxml(&path, &result.src, *offset, body)
                    } else {
                        crate::diag::error_block(&path, &result.src, *offset, body)
                    });
                }
            }
        }
    }
    blocks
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
    crate::resolve::candidates_for(&owner.package, &owner.imports, token)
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
