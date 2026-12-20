//! Source-path sibling pull for multi-file inputs (the `SourceList` /
//! `SourcePath` half of `resolveInheritance`).
//!
//! Java counterpart: after `parse1` the reference pulls every referenced but
//! uncompiled QName off the source path (`SourcePath.findSource`) and
//! recompiles the enlarged set, repeating until no new sources arrive. The
//! driver runs the same pull post-batch (`DependencyPreLink`), but that is
//! too late for `analyze`: a use of `helpers.Util` fails `Analyze1` before
//! the post-batch pull ever runs when only the target was staged. So
//! staging pre-pulls: every file-backed `.as` root is scanned for syntactic
//! pull hints ([`flex_resolve::resolve::as_source_hints`]), each hint resolved
//! via [`SourcePath::resolve_source`], hits staged as new roots, to a
//! fixpoint. Only `.as`/`.mxml` resolve (transcoder territory never stages
//! here); already-staged files (same canonical path), framework/player
//! QNames, and wildcard specs never stage. `.mxml` roots contribute no
//! hints (their component tags already stage through `stage_mxml_components`;
//! `Script`-body references are a noted gap).

use std::collections::HashSet;
use std::path::Path;

use flex_as3::adapters::included_file_paths;
use flex_resolve::resolve::{as_source_hints, is_external_qname, is_wildcard_spec};
use flex_resolve::{Source, SourcePath};

/// Runaway guard: newly staged files per compile.
const MAX_PULLED: usize = 256;

/// Stage every source-path file the roots reference but no root provides.
/// Returns the new roots (the caller appends); `roots` itself is untouched.
#[must_use]
pub fn stage_sibling_sources(roots: &[Source], source_path: &SourcePath) -> Vec<Source> {
    let mut known = HashSet::new();
    for root in roots {
        known.insert(canonical_key(root));
    }
    let mut pulled = Vec::new();
    let mut queue: Vec<Source> = roots
        .iter()
        .filter(|root| is_file_backed(root))
        .cloned()
        .collect();
    let mut scanned = HashSet::new();
    while let Some(source) = queue.pop() {
        if pulled.len() >= MAX_PULLED {
            break;
        }
        if !scanned.insert(source.name.clone()) {
            continue;
        }
        let Ok(text) = source.load_text() else {
            continue;
        };
        if mime_is_as(&source) {
            // Files this source splices in via `include "…"` are part
            // of its unit (the reference records them with
            // `Source.addFileIncludes`, `SyntaxTreeEvaluator.java:178`;
            // the ASC parser inlines them, `Parser.java:4756`), so a
            // hint naming one of their definitions must not stage the
            // included file as a unit of its own.
            let included: HashSet<std::path::PathBuf> =
                included_file_paths(&source, &text).into_iter().collect();
            pull_as_text(
                &text,
                source_path,
                &included,
                &mut known,
                &mut pulled,
                &mut queue,
            );
        }
    }
    pulled
}

/// Stage `-includes` classes as compilation roots (Java
/// `getIncludeClasses`): resolve each comma piece against the
/// source path and append hits not already staged. Unresolvable
/// pieces (framework classes) stage nothing.
pub fn stage_include_sources(
    roots: &mut Vec<Source>,
    includes: &[String],
    source_path: &SourcePath,
) {
    let mut known: HashSet<String> = roots.iter().map(canonical_key).collect();
    for value in includes {
        for piece in value.split(',') {
            let piece = piece.trim();
            if piece.is_empty() {
                continue;
            }
            if let Some(source) = source_path.resolve_source(piece)
                && known.insert(canonical_key(&source))
            {
                roots.push(source);
            }
        }
    }
}

/// Only real on-disk sources participate (generated/inline units have no
/// file context; resolving their references against the compile's working
/// directory would stage unrelated files).
fn is_file_backed(source: &Source) -> bool {
    if source.inline_text.is_some() {
        return false;
    }
    if source.file_path.is_some() {
        return true;
    }
    Path::new(&source.name).is_file()
}

fn mime_is_as(source: &Source) -> bool {
    source.mime == flex_resolve::mime::AS
}

/// Identity for de-duplication: the canonical filesystem path when the file
/// exists, else the verbatim name (stable for the same spelling).
fn canonical_key(source: &Source) -> String {
    if let Some(path) = &source.file_path {
        if let Ok(canonical) = path.canonicalize() {
            return canonical.to_string_lossy().into_owned();
        }
        return path.to_string_lossy().into_owned();
    }
    let path = Path::new(&source.name);
    if let Ok(canonical) = path.canonicalize() {
        return canonical.to_string_lossy().into_owned();
    }
    source.name.clone()
}

/// Scan one `.as` text for pull hints, stage every source-path hit, and
/// queue hits for transitive scanning.
fn pull_as_text(
    text: &str,
    source_path: &SourcePath,
    included: &HashSet<std::path::PathBuf>,
    known: &mut HashSet<String>,
    pulled: &mut Vec<Source>,
    queue: &mut Vec<Source>,
) {
    let hints = as_source_hints(text);
    // Dotted references resolve as written (every chain prefix: any level
    // may name the sibling file).
    let mut candidates: Vec<String> = hints.qnames.clone();
    for bare in &hints.bare_names {
        // The bare name itself first (top-level siblings: `nsA.as` for
        // `use namespace nsA`, `H1.as` for `new H1()`), then qualified by
        // the enclosing packages and wildcard imports. Resolver-precise
        // (bound locals never probe), so a hit is genuinely referenced.
        candidates.push(bare.clone());
        for package in &hints.packages {
            if !package.is_empty() {
                candidates.push(format!("{package}.{bare}"));
            }
        }
        for package in &hints.wildcard_packages {
            candidates.push(format!("{package}.{bare}"));
        }
    }
    for candidate in candidates {
        if is_wildcard_spec(&candidate) || is_external_qname(&candidate) {
            continue;
        }
        let Some(resolved) = source_path.resolve_source(&candidate) else {
            continue;
        };
        let key = canonical_key(&resolved);
        if included.contains(std::path::Path::new(&key)) {
            continue;
        }
        if known.insert(key) {
            queue.push(resolved.clone());
            pulled.push(resolved);
        }
    }
}
