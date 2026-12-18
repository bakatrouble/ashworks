//! Staged compilation checks over the parsed closure, split
//! out of `select` for file size: parse blocks, then the
//! externally-visible-definition count rule, then unresolved
//! references in header (barrier), definition conflicts
//! (reported alongside header errors, then aborting), and
//! signature/literal-signature (barriers), field and body
//! order. The first failing barrier stage aborts with no lint
//! warnings; field/body errors still emit lint warnings for
//! error-free units. See `select` module docs and
//! `docs/workflow/asdoc.md` §7 for the probed rules.

use std::collections::HashSet;
use std::path::PathBuf;

use crate::asdoc::args::AsdocArgs;
use crate::asdoc::discover;
use crate::asdoc::model::Document;
use crate::asdoc::select::SelectFailure;
use crate::asdoc::surface::{self, RefStage, Surface};
use crate::asdoc::universe::Universe;

/// One parsed unit in the compilation closure.
pub(crate) struct FileResult {
    pub(crate) path: PathBuf,
    pub(crate) part: Option<Document>,
    pub(crate) surface: Option<surface::Surface>,
    pub(crate) src: String,
    /// Parse/read error blocks (stage 1).
    pub(crate) blocks: Vec<String>,
    pub(crate) root: bool,
    pub(crate) is_mxml: bool,
}

/// Staged compile checks (see module docs): parse blocks, then the
/// definition-count rule, then unresolved references in
/// header/signature/literal-signature (barriers), field and body
/// order. The first failing barrier stage aborts.
pub(crate) fn check_stages<S: std::hash::BuildHasher>(
    args: &AsdocArgs,
    results: &mut [FileResult],
    swc_classes: &HashSet<String, S>,
    swc_tables: &flex_swc::LibraryMemberTables,
) -> Result<Vec<String>, SelectFailure> {
    let parse_blocks: Vec<String> = results
        .iter()
        .flat_map(|result| result.blocks.iter().cloned())
        .collect();
    if !parse_blocks.is_empty() {
        return Err(SelectFailure::CompileAborted {
            blocks: parse_blocks,
            warnings: Vec::new(),
        });
    }
    let blocks = defcount_blocks(args, results);
    if !blocks.is_empty() {
        return Err(SelectFailure::CompileAborted {
            blocks,
            warnings: Vec::new(),
        });
    }
    let documents: Vec<&Document> = results
        .iter()
        .filter_map(|result| result.part.as_ref())
        .collect();
    let mut universe = crate::asdoc::universe::Universe::build(
        &documents,
        swc_classes,
        &args.source_path,
        swc_tables,
    );
    // Inherited-conflict resolution (errors, not warnings:
    // runs regardless of `-warnings=false`) against a snapshot
    // of the parsed documents plus loaded SWC tables.
    let snapshot: Vec<Document> = documents.iter().map(|doc| (*doc).clone()).collect();
    resolve_inherited(results, &snapshot, &universe);
    // Header errors do not suppress definition conflicts
    // (probed: both report, header blocks first), but header
    // plus conflict blocks abort before every later stage and
    // emit no lint (barrier semantics).
    let mut ignored = HashSet::new();
    let mut blocks = collect_stage(RefStage::Header, results, &mut universe, &mut ignored);
    blocks.extend(collect_stage(
        RefStage::Conflict,
        results,
        &mut universe,
        &mut ignored,
    ));
    if !blocks.is_empty() {
        return Err(SelectFailure::CompileAborted {
            blocks,
            warnings: Vec::new(),
        });
    }
    // Barrier-stage aborts emit no lint warnings (probed:
    // signature errors suppress lint in every unit).
    for stage in [RefStage::Signature, RefStage::LiteralSig] {
        let mut ignored = HashSet::new();
        let blocks = collect_stage(stage, results, &mut universe, &mut ignored);
        if !blocks.is_empty() {
            return Err(SelectFailure::CompileAborted {
                blocks,
                warnings: Vec::new(),
            });
        }
    }
    // Field errors do not suppress body errors (probed); both
    // stages report, field blocks first.
    let mut error_units: HashSet<usize> = HashSet::new();
    let mut blocks = collect_stage(RefStage::Field, results, &mut universe, &mut error_units);
    blocks.extend(collect_stage(
        RefStage::Body,
        results,
        &mut universe,
        &mut error_units,
    ));
    // Lint warnings (probed): emitted for units with no errors
    // of their own, after any error blocks; never affect exit.
    // Deferred negative-uint checks resolve against the parsed
    // documents first (their warnings join the per-unit sets
    // and follow the same suppression rules).
    if args.warnings_enabled() {
        let mut surfaces: Vec<&mut Surface> = results
            .iter_mut()
            .filter_map(|result| result.surface.as_mut())
            .collect();
        crate::asdoc::negresolve::resolve_neg_uint(
            &mut surfaces,
            &snapshot,
            universe.library_tables,
        );
    }
    let warnings = if args.warnings_enabled() {
        lint_blocks(results, &error_units)
    } else {
        Vec::new()
    };
    if blocks.is_empty() {
        Ok(warnings)
    } else {
        Err(SelectFailure::CompileAborted { blocks, warnings })
    }
}

/// Definition-count error blocks (source-owned units must
/// have exactly one externally visible definition).
fn defcount_blocks(args: &AsdocArgs, results: &[FileResult]) -> Vec<String> {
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
            0 => blocks.push(crate::asdoc::diag::file_error_block(
                &path,
                "A file found in a source-path must have an externally visible definition. \
                 If a definition in the file is meant to be externally visible, \
                 please put the definition in a package.",
            )),
            1 => {}
            _ => blocks.push(crate::asdoc::diag::file_error_block(
                &path,
                &format!(
                    "A file found in a source-path can not have more than one externally \
                     visible definition. {}",
                    surface.definitions.join(";")
                ),
            )),
        }
    }
    blocks
}

/// Resolve inherited definition conflicts against the parsed
/// snapshot plus loaded SWC/builtin tables.
fn resolve_inherited<S: std::hash::BuildHasher>(
    results: &mut [FileResult],
    snapshot: &[Document],
    universe: &Universe<'_, S>,
) {
    let mut surfaces: Vec<&mut Surface> = results
        .iter_mut()
        .filter_map(|result| result.surface.as_mut())
        .collect();
    crate::asdoc::inheritconflict::resolve_inherited(
        &mut surfaces,
        snapshot,
        universe.library_tables,
        &universe.builtins,
    );
}

/// Formatted lint warning blocks for units with no errors,
/// in unit order, warnings sorted by offset within a unit
/// (the reference groups by line in a hash set — same-line
/// order is not stable there; offset order is ours).
fn lint_blocks(results: &[FileResult], error_units: &HashSet<usize>) -> Vec<String> {
    let mut blocks = Vec::new();
    for (idx, result) in results.iter().enumerate() {
        if error_units.contains(&idx) {
            continue;
        }
        let Some(surface) = &result.surface else {
            continue;
        };
        if surface.warnings.is_empty() {
            continue;
        }
        let path = result.path.display().to_string();
        let mut warnings: Vec<&(usize, String)> = surface.warnings.iter().collect();
        warnings.sort_by_key(|(offset, _)| *offset);
        for (offset, body) in warnings {
            blocks.push(if result.is_mxml {
                crate::asdoc::diag::warning_block_mxml(&path, &result.src, *offset, body)
            } else {
                crate::asdoc::diag::warning_block(&path, &result.src, *offset, body)
            });
        }
    }
    blocks
}

/// Render one stage's diagnostics across all units.
fn collect_stage<S: std::hash::BuildHasher>(
    stage: RefStage,
    results: &[FileResult],
    universe: &mut Universe<'_, S>,
    error_units: &mut HashSet<usize>,
) -> Vec<String> {
    let mut blocks = Vec::new();
    for (idx, result) in results.iter().enumerate() {
        let Some(surface) = &result.surface else {
            continue;
        };
        let path = result.path.display().to_string();
        for reference in surface.refs.iter().filter(|r| r.stage == stage) {
            let diagnostics = crate::asdoc::universe::resolve_reference(reference, universe);
            if !diagnostics.is_empty() {
                error_units.insert(idx);
            }
            for _ in 0..reference.repeat {
                for (offset, body) in &diagnostics {
                    blocks.push(if result.is_mxml {
                        crate::asdoc::diag::error_block_mxml(&path, &result.src, *offset, body)
                    } else {
                        crate::asdoc::diag::error_block(&path, &result.src, *offset, body)
                    });
                }
            }
        }
    }
    blocks
}
