//! Link-report detail passes: script inventory, inheritance split,
//! per-use dependency enrichment and external classification.
//!
//! Extracted from [`super::link_report::emit_link_report`] along phase
//! seams so each file stays under the layout cap; behavior is unchanged
//! (moved verbatim, data threaded through parameters).

use std::collections::HashSet;

use super::link_report::probe_package_qualification;

mod enrich;

use enrich::enrich_deps;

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
                &format!(
                    "{}({})",
                    flex_linker::report_location_name(&script.swc_location),
                    script.defs.join(", ")
                ),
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
pub(super) struct Qualify<'a> {
    pair_candidates: &'a [String],
    linked: &'a HashSet<String>,
    is_extern: &'a dyn Fn(&str) -> bool,
    ctx: Option<&'a flex_swc::SwcContext>,
}

/// Resolve one local script's `pre`/`deps` (ABC pairing, per-use
/// enrichment, reportable filter).
#[expect(
    clippy::too_many_arguments,
    reason = "report resolution context threads through one call"
)]
pub(crate) fn resolve_local_script(
    script: &mut flex_linker::ReportScript,
    abc: Option<&[u8]>,
    dep_kinds: &[flex_ids::DepKinds],
    linked: &HashSet<String>,
    is_extern: &dyn Fn(&str) -> bool,
    ctx: Option<&flex_swc::SwcContext>,
    debug: bool,
    as3: bool,
    chain_bases: &[String],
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
    let (pres, deps) = pair_pres(&driver_raw, abc, &qualify, dep_kinds);
    let deps = enrich_deps(&script.defs, &pres, deps, abc, &qualify, debug, chain_bases);
    // Every AS3-mode reference script carries the implicit `AS3` edge;
    // ES3 mode (`-as3=false`, measured against the binary SDK) records
    // none — the namespace set ASC builds simply lacks it, for local
    // units only (framework catalog edges keep their `AS3` dep).
    let mut deps = deps;
    if as3 {
        if !deps.iter().any(|id| id == "AS3") {
            deps.push("AS3".to_string());
        }
    } else {
        deps.retain(|id| id != "AS3");
    }
    script.pres = super::report_pres::finish_pres(&script.defs, pres);
    script.deps = deps
        .into_iter()
        .filter(|id| {
            flex_linker::is_link_id(id) && flex_linker::is_reportable_dep(id, linked, is_extern)
        })
        .collect();
}

/// Prerequisites from the unit's own ABC extends/implements; the
/// bare-base/import pairing covers class-less ABCs (documented fallback).
fn pair_pres(
    driver_raw: &[String],
    abc: Option<&[u8]>,
    qualify: &Qualify<'_>,
    dep_kinds: &[flex_ids::DepKinds],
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
    let mut pres: Vec<String> = abc_pres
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
    super::report_pres::promote_graph_pres(&mut pres, driver_raw, dep_kinds);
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
/// Implicit top-level names the reference never records as local per-use
/// edges (measured against the binary SDK): the compiler's own default
/// types (`Object`, `Array`, `Class`, `Function`, `Vector`, plus the
/// primitives) never appear, even for value uses (`new Object()`), while
/// other top-level classes (`Error`, `Math`, `Date`, `QName`, `XML`) do.
/// The bare language names `Namespace`, `undefined` and `NaN` are likewise
/// never edges in any position (value load, `new Namespace(...)`,
/// type-only or parameter use — measured against the binary SDK;
/// dotted user classes named `Namespace` keep their edge).
/// `flash.utils:getDefinitionByName` is likewise absent, but only in units
/// whose direct superclass is `mx.managers:SystemManager` (the generated
/// SystemManager subclass; user classes with other bases keep the edge).
pub(super) const IMPLICIT_TOP_LEVEL: &[&str] = &[
    "Object",
    "Array",
    "Class",
    "Function",
    "Namespace",
    "undefined",
    "NaN",
    "__AS3__.vec:Vector",
    "__AS3__.vec.Vector",
];

/// Package-less **function** definitions the reference never records as a
/// local dependency edge (measured against the binary SDK): ASC resolves an
/// unqualified function reference through the open namespace as a
/// `MultiName`, and `CULinkable.addDeps` only keeps `QName`s — so
/// `parseInt(...)`, `isNaN(...)`, `trace(...)` never appear while
/// package-less *classes* used the same way (`Math.abs`, `new Date`,
/// `JSON.parse`) do. The list is the function half of playerglobal's
/// `Object` script plus the package-less `describeType`; qualified
/// functions (`flash.utils:getTimer`) are ordinary edges and stay.
pub(super) const TOP_LEVEL_FUNCTIONS: &[&str] = &[
    "decodeURI",
    "decodeURIComponent",
    "encodeURI",
    "encodeURIComponent",
    "isNaN",
    "isFinite",
    "parseInt",
    "parseFloat",
    "escape",
    "unescape",
    "isXMLName",
    "trace",
    "describeType",
];
