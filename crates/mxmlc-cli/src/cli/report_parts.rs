//! Link-report detail passes: script inventory, inheritance split,
//! per-use dependency enrichment and external classification.
//!
//! Extracted from [`super::link_report::emit_link_report`] along phase
//! seams so each file stays under the layout cap; behavior is unchanged
//! (moved verbatim, data threaded through parameters).

use std::collections::HashSet;

use super::link_report::probe_package_qualification;

/// Local scripts plus their unit ABCs (index-aligned) for inheritance
/// recovery: version stamps fold into ProductInfo/Metadata, theme
/// inputs are never reference linkables, and unreachable units (theme
/// style modules, unused bundles — nothing traverses to them) never
/// export, mirroring `DependencyWalker.traverse`.
pub(crate) fn build_local_scripts(
    input: &flex_compiler_core::LinkInput,
    theme_sources: &HashSet<String>,
    reachable: &HashSet<String>,
) -> (Vec<flex_linker::ReportScript>, Vec<Option<Vec<u8>>>) {
    let mut scripts = Vec::new();
    let mut local_abcs: Vec<Option<Vec<u8>>> = Vec::new();
    for unit in &input.units {
        if flex_linker::is_version_stamp(&unit.source_name, &unit.definitions) {
            continue; // folded into ProductInfo/Metadata, never linked
        }
        if theme_sources.contains(&unit.source_name) {
            continue; // staged theme input, never a reference linkable
        }
        if !reachable.contains(&unit.source_name) {
            continue; // unreachable unit, never exported
        }
        // Reference `CULinkable.getName()` is the absolute source path
        // (`Source.getName()`); relativize the runner's relative file
        // spec for display, like the output line. Generated names (no
        // file on disk) keep their bare form.
        let display_name = {
            let path = std::path::Path::new(&unit.source_name);
            if path.is_absolute() {
                unit.source_name.clone()
            } else if let Ok(cwd) = std::env::current_dir() {
                let abs = cwd.join(path);
                if abs.is_file() {
                    // Drop `.` segments the source-path join leaves
                    // (`/cwd/./fxg/x.fxg` → `/cwd/fxg/x.fxg`).
                    abs.components()
                        .filter(|part| !matches!(part, std::path::Component::CurDir))
                        .collect::<std::path::PathBuf>()
                        .to_string_lossy()
                        .into_owned()
                } else {
                    unit.source_name.clone()
                }
            } else {
                unit.source_name.clone()
            }
        };
        // `Source.getLastModified()` for file sources; staged/generated
        // names that never hit the filesystem fall back to 0 (harnesses
        // normalize `mod` anyway).
        let modtime = std::fs::metadata(&unit.source_name)
            .and_then(|meta| {
                meta.modified()
                    .map_err(|_| std::io::Error::other("no mtime"))
            })
            .and_then(|time| {
                time.duration_since(std::time::UNIX_EPOCH)
                    .map_err(|_| std::io::Error::other("pre-epoch mtime"))
            })
            .map_or(0, |age| i64::try_from(age.as_millis()).unwrap_or(i64::MAX));
        // Real unit ABC bytes (`CompilationUnit.bytes` is the `abc_emit`
        // image, the same bytes `unit.bytes.size()` measures in Java).
        let size = unit.bytes.as_ref().map_or(0, Vec::len) as u64;
        // Reference `CULinkable` defs (`BasicTests`, default-package
        // `HelloWorld`); the driver sometimes qualifies what the reference
        // leaves bare — see `report_def_name` (report surface only).
        let defs: Vec<String> = unit
            .definitions
            .iter()
            .map(|def| flex_linker::report_def_name(&unit.source_name, def))
            .collect();
        let mut script = flex_linker::unit_script_report(
            &display_name,
            modtime,
            size,
            &defs,
            &unit.dependencies,
        );
        // Reference `Optimizer.optimize(bytes).size()`: re-encode the
        // script with debug info and every metadata entry stripped plus
        // the PostLink peephole — exactly the single-input frame merge,
        // so the merge doubles as the optimizer here.
        if let Some(bytes) = unit.bytes.as_ref() {
            script.optimized_size = super::report_externs::optimized_size(bytes);
        }
        // Inheritance split needs the full linked-def set; recovered
        // below once framework scripts are built.
        local_abcs.push(unit.bytes.clone());
        scripts.push(script);
    }
    (scripts, local_abcs)
}

/// Framework scripts: real `library.swf` entries with `[ResourceBundle]`
/// edges per locale, or bare-def fallbacks when hermetic (no SWC context).
pub(crate) fn build_framework_scripts(
    framework: &[flex_linker::FrameworkScript],
    ctx: Option<&flex_swc::SwcContext>,
    locales: &[String],
    externs: &HashSet<String>,
) -> Vec<flex_linker::ReportScript> {
    // Extern-linkage scripts (RSL externs, player globals) never visit
    // the linker's traverse, so they never appear in the report —
    // only scripts with at least one linked (non-extern) def export.
    let linked: Vec<&flex_linker::FrameworkScript> = framework
        .iter()
        .filter(|script| {
            script
                .defs
                .iter()
                .any(|def| !externs.contains(def.as_str()))
        })
        .collect();
    let mut scripts = Vec::new();
    if let Some(ctx) = ctx {
        for script in linked {
            let mut entry = flex_linker::framework_script_report(script, ctx);
            entry.optimized_size = super::report_externs::optimized_size(&script.abc);
            // `[ResourceBundle]` edges from the script's own ABC, per
            // locale (`AbcCompiler` re-analysis + `checkResourceBundles`).
            for bundle in flex_linker::resource_bundle_names(&script.abc) {
                for locale in locales {
                    entry
                        .deps
                        .push(flex_linker::resource_bundle_id(locale, &bundle));
                }
            }
            scripts.push(entry);
        }
    } else {
        // No SWC context (hermetic configs): fall back to bare defs with
        // the linked ABC size so the script inventory still round-trips.
        for script in linked {
            scripts.push(flex_linker::unit_script_report(
                &format!("{}({})", script.swc_location, script.defs.join(", ")),
                0,
                script.abc.len() as u64,
                &script.defs,
                &[],
            ));
        }
    }
    scripts
}

/// Linked-definition set (both folds: driver defs are dotted, catalog
/// defs colon-folded) for the inheritance pairing and dead-edge prune.
pub(crate) fn collect_linked(scripts: &[flex_linker::ReportScript]) -> HashSet<String> {
    let mut linked: HashSet<String> = HashSet::new();
    for script in scripts {
        for def in &script.defs {
            linked.insert(def.clone());
            linked.insert(flex_linker::fold_qname(def));
            linked.insert(def.replace(':', "."));
        }
    }
    linked
}

/// Shared qualification context for bare-name pairing: the driver's
/// folded import scope, the linked set, the extern test and the SWC
/// package index.
struct Qualify<'a> {
    pair_candidates: &'a [String],
    linked: &'a HashSet<String>,
    is_extern: &'a dyn Fn(&str) -> bool,
    ctx: Option<&'a flex_swc::SwcContext>,
}

/// Resolve one local script's `pre`/`deps`: ABC-backed pairing when the
/// unit carries classes, driver-shape split otherwise, then per-use
/// enrichment and the reportable filter.
pub(crate) fn resolve_local_script(
    script: &mut flex_linker::ReportScript,
    abc: Option<&[u8]>,
    linked: &HashSet<String>,
    is_extern: &dyn Fn(&str) -> bool,
    ctx: Option<&flex_swc::SwcContext>,
) {
    let raw_pres = std::mem::take(&mut script.pres);
    let raw_deps = std::mem::take(&mut script.deps);
    let driver_raw: Vec<String> = raw_pres.into_iter().chain(raw_deps).collect();
    // Import-scope candidates for bare-name pairing (folded; `.*`/`:*`
    // suffixes survive folding for `resolve_bare_pair`).
    let pair_candidates: Vec<String> = driver_raw
        .iter()
        .map(|id| flex_linker::fold_qname(id))
        .collect();
    let qualify = Qualify {
        pair_candidates: &pair_candidates,
        linked,
        is_extern,
        ctx,
    };
    let (pres, deps) = pair_pres(&driver_raw, abc, &qualify);
    let deps = enrich_deps(&script.defs, &pres, deps, abc, &qualify);
    // Every reference script carries the implicit `AS3` edge.
    let mut deps = deps;
    if !deps.iter().any(|id| id == "AS3") {
        deps.push("AS3".to_string());
    }
    script.pres = pres
        .into_iter()
        .filter(|id| flex_linker::is_link_id(id))
        .collect();
    script.deps = deps
        .into_iter()
        .filter(|id| {
            flex_linker::is_link_id(id) && flex_linker::is_reportable_dep(id, linked, is_extern)
        })
        .collect();
}

/// Prerequisites from the unit's own ABC (`InstanceInfo`
/// extends/implements — `AbcCompiler` fidelity); the bare-base/import
/// pairing covers ABCs that carry no classes (never for emitter output,
/// kept as a documented fallback).
fn pair_pres(
    driver_raw: &[String],
    abc: Option<&[u8]>,
    qualify: &Qualify<'_>,
) -> (Vec<String>, Vec<String>) {
    let abc_pres: Vec<String> = abc.map_or_default(|abc| {
        flex_linker::unit_inheritance(abc)
            .into_iter()
            .map(|id| flex_linker::fold_qname(&id))
            .collect()
    });
    if abc_pres.is_empty() {
        return flex_linker::split_inheritance(driver_raw, qualify.linked, qualify.is_extern);
    }
    // ABC supers sometimes resolve package-less (bare source-level names:
    // the driver qualifies the same edge via imports, e.g. bare
    // `MovieClip` vs `flash.display.MovieClip`). Pair those back up —
    // through the driver's import scope, the linked set, then the SWC
    // package index — so `pre` carries the qualified edge the reference
    // records.
    let pres: Vec<String> = abc_pres
        .into_iter()
        .map(|pre| {
            if pre.contains(['.', ':']) {
                return pre;
            }
            flex_linker::resolve_bare_pair(
                &pre,
                qualify.pair_candidates,
                qualify.linked,
                qualify.is_extern,
            )
            .map(|(_, qualified)| qualified)
            .or_else(|| {
                let qualified = flex_linker::qualify_bare_id(&pre, qualify.linked);
                (qualified != pre).then_some(qualified)
            })
            .or_else(|| probe_package_qualification(&pre, qualify.ctx))
            .unwrap_or(pre)
        })
        .collect();
    let rest: Vec<String> = driver_raw
        .iter()
        .map(|id| flex_linker::fold_qname(id))
        .filter(|id| !pres.contains(id))
        .collect();
    (pres, rest)
}

/// Per-use dependency details from the unit's own ABC (`AbcCompiler`
/// re-analysis fidelity): the driver records import specs
/// (`flash.text.*`) where the reference records the qualified names the
/// code actually uses (`flash.text:TextField`). Newcomers qualify through
/// the driver's import scope, the linked set, or the SWC package index,
/// and are kept only when the link resolves them (linked def,
/// context-known id, or resource-bundle id) — private member junk never
/// resolves and is dropped here.
fn enrich_deps(
    defs: &[String],
    pres: &[String],
    mut requires: Vec<String>,
    abc: Option<&[u8]>,
    qualify: &Qualify<'_>,
) -> Vec<String> {
    let mut covered: HashSet<String> = pres.iter().cloned().collect();
    covered.extend(requires.iter().cloned());
    // Emitter-spliced base ancestors are not per-use edges (only the `pre`).
    let ancestors: HashSet<String> = pres
        .iter()
        .flat_map(|pre| {
            flex_compiler_core::abc_emit::playerglobal_ancestors(&pre.replace(':', "."))
        })
        .collect();
    // A script never depends on itself or re-states its prerequisites:
    // seed both (every fold) so per-use newcomers below cannot re-add
    // them under a different spelling.
    for def in defs {
        covered.insert(def.clone());
        covered.insert(flex_linker::fold_qname(def));
        covered.insert(def.replace(':', "."));
    }
    if let Some(abc) = abc {
        for name in flex_linker::abc_reference_names(abc) {
            let folded = flex_linker::fold_qname(&name);
            if !flex_linker::is_link_id(&folded)
                || covered.contains(&folded)
                || covered.contains(&name)
                || ancestors.contains(&folded.replace(':', "."))
            {
                continue;
            }
            let qualified: Option<String> = if folded.contains(['.', ':']) {
                if qualify.linked.contains(&folded)
                    || flex_linker::is_resource_bundle_id(&folded)
                    || qualify
                        .ctx
                        .and_then(|ctx| ctx.lookup_def(&folded))
                        .is_some()
                {
                    Some(folded.clone())
                } else {
                    None
                }
            } else {
                qualify_bare_newcomer(&folded, qualify)
            };
            if let Some(id) = qualified {
                // Post-qualification dedup: the pre-check above runs on the
                // raw spelling, so a bare newcomer pairing up to an
                // already-covered qualified id is dropped here.
                if covered.insert(id.clone()) {
                    requires.push(id);
                }
            }
        }
    }
    requires
}

/// Top-level primitive value types (signature/coercion-only in the pool).
const PRIMITIVE_VALUE_TYPES: &[&str] = &["String", "int", "uint", "Number", "Boolean"];

/// Qualify one bare per-use name: import scope, linked set, package
/// index, then the player-context fallback (top-level builtins like
/// `Error`/`Object`/`AS3`/`trace` resolve there; anything else bare
/// never does and is dropped).
fn qualify_bare_newcomer(folded: &str, qualify: &Qualify<'_>) -> Option<String> {
    // Primitives come from signatures/coercions only (no local per-use edge).
    if PRIMITIVE_VALUE_TYPES.contains(&folded) && !qualify.linked.contains(folded) {
        return None;
    }
    flex_linker::resolve_bare_pair(
        folded,
        qualify.pair_candidates,
        qualify.linked,
        qualify.is_extern,
    )
    .map(|(_, qualified)| qualified)
    .or_else(|| {
        let qualified = flex_linker::qualify_bare_id(folded, qualify.linked);
        (qualified != folded).then_some(qualified)
    })
    .or_else(|| probe_package_qualification(folded, qualify.ctx))
    .or_else(|| {
        (qualify.linked.contains(folded)
            || flex_linker::is_resource_bundle_id(folded)
            || qualify.ctx.and_then(|ctx| ctx.lookup_def(folded)).is_some())
        .then(|| folded.to_string())
    })
}

/// Resolve one framework script's `pre`/`deps` (folded). The reference
/// `DependencyWalker.dump` lists every catalog edge of a visited script,
/// linked or not (an unlinked dep under `-include-inheritance-
/// dependencies-only` still prints) — so unlike local units, framework
/// edges are never pruned here.
pub(crate) fn resolve_framework_script(
    script: &mut flex_linker::ReportScript,
    linked: &HashSet<String>,
    is_extern: &dyn Fn(&str) -> bool,
) {
    let _ = (linked, is_extern);
    for slots in [&mut script.pres, &mut script.deps] {
        *slots = std::mem::take(slots)
            .into_iter()
            .map(|id| flex_linker::fold_qname(&id))
            .filter(|id| flex_linker::is_link_id(id))
            .collect();
    }
}
