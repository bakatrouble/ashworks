//! Framework closure resolution for the assemble phase: roots, package
//! expansion, and the shared closure walk. Split from [`super::assemble`]
//! (layout cap).

use std::collections::HashSet;
use std::process::ExitCode;

use super::framework;
use crate::mxmlc::movie::settings::is_generated_loader;

/// Shared inputs for [`resolve_framework_closure`]: the compiled units,
/// their reachable subset, and the framework context to close over.
pub(crate) struct ClosureRequest<'a> {
    pub(crate) units: &'a [ash_linker::LinkUnit],
    pub(crate) reachable: &'a HashSet<String>,
    pub(crate) local_defs: &'a HashSet<String>,
    pub(crate) framework_inputs: Option<&'a framework::FrameworkInputs>,
    pub(crate) extra_roots: &'a [String],
    pub(crate) inheritance_only: bool,
    pub(crate) target: &'a str,
    /// Configured locales: `[ResourceBundle]` edges fan out per locale.
    pub(crate) locales: &'a [String],
    /// Configuration externs (`CssCompiler.preprocess` standard set for a
    /// CSS-module target): classified as externs before the catalog lookup.
    pub(crate) forced_externs: &'a HashSet<String>,
}

/// Closure roots: frame classes plus forced roots under
/// `-include-inheritance-dependencies-only`, else every reachable unit
/// reference (reference `DependencyWalker.traverse` roots).
pub(crate) fn collect_closure_roots(
    units: &[ash_linker::LinkUnit],
    reachable: &HashSet<String>,
    extra_roots: &[String],
    inheritance_only: bool,
) -> Vec<String> {
    let mut roots: Vec<String> = Vec::new();
    if inheritance_only {
        for unit in units.iter().filter(|unit| unit.is_root) {
            roots.extend(unit.definitions.iter().cloned());
        }
    } else {
        for unit in units {
            if !reachable.contains(&unit.name) {
                continue;
            }
            if ash_linker::is_version_stamp(&unit.name, &unit.definitions) {
                continue;
            }
            // A generated loader subclass implements `ISWFContext`
            // (`PreLink` codegen); our generated source cannot import
            // `flashx.*` (analyzer symbol table), so its prerequisite is
            // seeded here — the reference links that textLayout script.
            if unit.definitions.iter().any(|def| is_generated_loader(def)) {
                roots.push("flashx.textLayout.compose.ISWFContext".to_string());
            }
            roots.extend(unit.references.iter().map(ToString::to_string));
        }
    }
    roots.extend(extra_roots.iter().cloned());
    roots
}

/// Expand trailing-`.*` (or `:*`) specs and bare package names to every
/// merged winner in that package (an over-approximation of "actually
/// reachable"); anything else flows through verbatim.
pub(crate) fn expand_closure_roots(
    roots: &[String],
    inputs: &framework::FrameworkInputs,
) -> Vec<String> {
    let mut expanded: Vec<String> = Vec::with_capacity(roots.len());
    for root in roots {
        let package: Option<String> =
            if let Some(prefix) = root.strip_suffix(".*").or_else(|| root.strip_suffix(":*")) {
                Some(prefix.to_string())
            } else if (root.contains('.') || root.contains(':'))
                && inputs.ctx.lookup_def(root).is_none()
            {
                Some(root.clone())
            } else {
                None
            };
        match package {
            None => expanded.push(root.clone()),
            Some(package) => {
                let dotted = ash_ids::QName::parse_any(&package).to_string();
                let mut hits = 0;
                for (def, _) in inputs.group.iter_defs() {
                    let pkg = ash_ids::QName::parse_any(def).package().as_str();
                    if pkg == dotted.as_str() || pkg == package.as_str() {
                        expanded.push(def.clone());
                        hits += 1;
                    }
                }
                if hits == 0 {
                    expanded.push(root.clone());
                }
            }
        }
    }
    expanded
}

/// Roots that resolve to a linked script are linked; every other root was
/// visited and may surface in `external-defs`.
pub(crate) fn mark_unlinked_roots(
    traversed: &mut HashSet<String>,
    expanded: &[String],
    local_defs: &HashSet<String>,
    linked: &HashSet<String>,
) {
    for root in expanded {
        if local_defs.contains(root.as_str())
            || local_defs.contains(&root.replace(':', "."))
            || local_defs.contains(&root.replace('.', ":"))
        {
            continue;
        }
        let mut linked_hit = linked.contains(root.as_str());
        for variant in [root.replace(':', "."), root.replace('.', ":")] {
            if linked.contains(variant.as_str()) {
                linked_hit = true;
                break;
            }
        }
        if !linked_hit {
            traversed.insert(root.clone());
        }
    }
}

/// Resolve the framework closure over the SWC context: expand trailing-`.*`
/// (or `:*`) import specs and bare package names to every merged winner in
/// that package (an over-approximation of "actually reachable"), then run
/// the shared closure walk. Unresolvable roots surface as link errors.
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

pub(crate) fn resolve_framework_closure(
    req: &ClosureRequest<'_>,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&super::driver_typed::DiagnosticCollector>,
) -> Result<FrameworkResolution, ExitCode> {
    let mut framework_scripts: Vec<ash_linker::FrameworkScript> = Vec::new();
    let mut framework_externs: HashSet<String> = HashSet::new();
    // Defs the traversal actually visited (roots resolved against the
    // context plus the closure's extern/missing sets): only these can
    // surface in `external-defs` — a merely-referenced dep (e.g. an
    // untraversed `di` edge under `-include-inheritance-dependencies-only`)
    // stays invisible, like the reference.
    let mut traversed: HashSet<String> = HashSet::new();
    if let Some(inputs) = req.framework_inputs {
        let roots = collect_closure_roots(
            req.units,
            req.reachable,
            req.extra_roots,
            req.inheritance_only,
        );
        // The single-file driver records raw import specs (`mx.controls.*`)
        // where Java's ASC analysis would record per-use QNames (method-level
        // resolution is blocker 5): expand to every merged winner.
        let expanded = expand_closure_roots(&roots, inputs);
        match ash_linker::resolve_framework_closure(
            &expanded,
            req.local_defs,
            &inputs.ctx,
            &inputs.cache,
            // `-include-inheritance-dependencies-only`: plain `s`/`e`
            // dependency edges never traverse (reference `LinkState`).
            req.inheritance_only,
            req.locales,
            req.forced_externs,
        ) {
            Ok(closure) => {
                framework_scripts = closure.scripts;
                framework_externs = closure.extern_refs.into_iter().collect();
                traversed.extend(closure.unresolved);
                traversed.extend(framework_externs.iter().cloned());
            }
            Err(error) => {
                let block = DiagnosticBlock::file_line(
                    req.target,
                    ReportedSeverity::Error,
                    error.to_string(),
                )
                .with_code(ReportedCode::Link);
                let _ = writeln!(stderr, "{}", block.render());
                super::driver_typed::collect_block(records, &block);
                return Err(ExitCode::from(1));
            }
        }
        // `DependencyWalker.traverse` runs once per frame: the generated
        // loader frame is traversed first with `allowExternal=false`, so a
        // configuration extern reachable from the loader chain is resolved
        // (linked), not suppressed. Our single closure pass mirrors that by
        // walking the loader unit's own edges with no forced externs and
        // unioning the result (loader-frame scripts).
        if !req.forced_externs.is_empty() {
            let mut loader_roots: Vec<String> = Vec::new();
            for unit in req
                .units
                .iter()
                .filter(|unit| req.reachable.contains(&unit.name))
            {
                if !unit.definitions.iter().any(|def| is_generated_loader(def)) {
                    continue;
                }
                loader_roots.extend(unit.inherits.iter().map(ToString::to_string));
                loader_roots.extend(unit.references.iter().map(ToString::to_string));
            }
            if !loader_roots.is_empty() {
                loader_roots.push("flashx.textLayout.compose.ISWFContext".to_string());
                let expanded = expand_closure_roots(&loader_roots, inputs);
                match ash_linker::resolve_framework_closure(
                    &expanded,
                    req.local_defs,
                    &inputs.ctx,
                    &inputs.cache,
                    req.inheritance_only,
                    req.locales,
                    &HashSet::new(),
                ) {
                    Ok(loader) => {
                        merge_loader_closure(
                            &mut framework_scripts,
                            &mut framework_externs,
                            loader,
                        );
                    }
                    Err(error) => {
                        let block = DiagnosticBlock::file_line(
                            req.target,
                            ReportedSeverity::Error,
                            error.to_string(),
                        )
                        .with_code(ReportedCode::Link);
                        let _ = writeln!(stderr, "{}", block.render());
                        super::driver_typed::collect_block(records, &block);
                        return Err(ExitCode::from(1));
                    }
                }
            }
        }
        // Expanded roots that resolve to a linked (library) script are
        // linked, not traversed-undefined; every other root (extern or
        // missing) was visited and may surface in `external-defs`.
        let linked: HashSet<String> = framework_scripts
            .iter()
            .flat_map(|script| script.defs.iter().cloned())
            .collect();
        mark_unlinked_roots(&mut traversed, &expanded, req.local_defs, &linked);
    }
    Ok(FrameworkResolution {
        framework_scripts,
        framework_externs,
        traversed,
    })
}

/// Generated classes that Java force-adds to `configuration.getIncludes()`
/// because no other code references them by name (`PreLink.java:2667-2670`:
/// "Ensure that this class gets linked in … ResourceManager looks it up by
/// name"). Return the class definition when a compiled unit actually provides
/// it, so the assemble phase can promote it to a link root like an explicit
/// `-includes` entry.
pub(crate) fn forced_generated_roots(units: &[ash_resolve::CompilationUnit]) -> Vec<String> {
    let def = ash_prelink::codegen::BUNDLE_INFO_CLASS;
    if units.iter().any(|u| {
        u.defs
            .definitions()
            .any(|d| d == ash_ids::QName::parse_any(def))
    }) {
        vec![def.to_string()]
    } else {
        Vec::new()
    }
}

/// Union a loader-frame closure into the app-frame closure (scripts by
/// owning SWC + script name). A configuration extern the loader frame
/// resolved is linked, so it stops being external (`LinkState.resolve`
/// removes it from `extdefs` when `allowExternal` is false) — drop it from
/// the app frame's extern set.
fn merge_loader_closure(
    scripts: &mut Vec<ash_linker::FrameworkScript>,
    externs: &mut HashSet<String>,
    loader: ash_linker::FrameworkClosure,
) {
    let mut have: HashSet<(String, String)> = scripts
        .iter()
        .map(|script| (script.swc_location.clone(), script.script_name.clone()))
        .collect();
    for script in loader.scripts {
        for def in &script.defs {
            externs.remove(&ash_linker::fold_qname(def));
        }
        if have.insert((script.swc_location.clone(), script.script_name.clone())) {
            scripts.push(script);
        }
    }
}

/// Link roots for user-defined resource bundles. `CompilerAPI.processResourceBundles`
/// resolves every name in a compilation unit's `resourceBundleHistory` and
/// adds a dependency edge to the compiled `.properties` unit providing it
/// (`CompilerAPI.java:4261-4290`); seed the bundle fixed point from those
/// names so a bundle named only by an MXML `@Resource` directive (absent
/// from every framework script's `[ResourceBundle]` edge) still gets linked.
/// A generated locale bundle unit provides `en_US$B_properties` but never
/// consumes a bundle, so it is skipped to avoid self-rooting.
pub(crate) fn user_bundle_roots(driven: &super::drive::Driven) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for unit in &driven.link_input.units {
        let all_defs: Vec<ash_ids::QName> = unit.defs.definitions().collect();
        if !all_defs.is_empty() && all_defs.iter().all(|name| name.to_string().contains('$')) {
            continue;
        }
        for name in &unit.assets.resource_bundle_history {
            for locale in &driven.locales {
                let id = ash_linker::resource_bundle_id(locale, name.name.as_str());
                if !out.contains(&id) {
                    out.push(id);
                }
            }
        }
    }
    out
}

/// Resolved framework closure plus the report inputs hanging off it.
/// Locale resource-bundle units (`en_US$<bundle>_properties`) that linked
/// framework scripts name through their `[ResourceBundle]` edges and that a
/// compiled unit provides. Returned as definition roots, skipping `have`.
pub(crate) fn rb_unit_roots(
    framework: &[ash_linker::FrameworkScript],
    units: &[ash_linker::LinkUnit],
    locales: &[String],
    have: &[String],
) -> Vec<String> {
    let provided: HashSet<&str> = units
        .iter()
        .flat_map(|unit| unit.definitions.iter().map(String::as_str))
        .collect();
    let mut out: Vec<String> = Vec::new();
    for script in framework {
        for bundle in ash_linker::resource_bundle_names(&script.abc) {
            for locale in locales {
                let id = ash_linker::resource_bundle_id(locale, &bundle);
                if provided.contains(id.as_str()) && !have.contains(&id) && !out.contains(&id) {
                    out.push(id);
                }
            }
        }
    }
    out
}

pub(crate) struct FrameworkResolution {
    /// Linked SWC scripts in export order.
    pub(crate) framework_scripts: Vec<ash_linker::FrameworkScript>,
    /// Extern-linkage defs actually referenced (RSL/player).
    pub(crate) framework_externs: HashSet<String>,
    /// Defs the traversal visited without linking (extern or missing).
    pub(crate) traversed: HashSet<String>,
}
