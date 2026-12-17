//! Dependency enrichment tail (split from `report_parts`).

use std::collections::HashSet;

use super::super::link_report::probe_package_qualification;
use super::{IMPLICIT_TOP_LEVEL, Qualify, TOP_LEVEL_FUNCTIONS};

/// `true` when `folded` (either spelling) names a generated-loader base
/// whose subclasses drop the `getDefinitionByName` per-use edge
/// (`mx.managers:SystemManager`, `mx.core:FlexModuleFactory` — measured
/// reference behavior on the generated SystemManager/factory subclasses;
/// user classes with other bases keep the edge).
pub(super) fn is_loader_base(folded: &str) -> bool {
    matches!(
        folded,
        "mx.managers:SystemManager"
            | "mx.managers.SystemManager"
            | "mx.core:FlexModuleFactory"
            | "mx.core.FlexModuleFactory"
    )
}

/// `true` when a per-use name is never a local dependency edge: the
/// compiler-implicit top-level names, plus `getDefinitionByName` in
/// `SystemManager` subclasses (measured reference behavior). In debug
/// mode the reference keeps `trace(...)` calls (`omit-trace` off), so
/// `trace` is an ordinary edge there.
pub(super) fn is_implicit_dep(folded: &str, sm_subclass: bool, debug: bool) -> bool {
    if debug && folded == "trace" {
        return false;
    }
    if IMPLICIT_TOP_LEVEL.contains(&folded) || TOP_LEVEL_FUNCTIONS.contains(&folded) {
        return true;
    }
    if sm_subclass {
        let dotted = folded.replace(':', ".");
        if dotted == "flash.utils.getDefinitionByName" {
            return true;
        }
    }
    false
}

pub(super) fn enrich_deps(
    defs: &[String],
    pres: &[String],
    mut requires: Vec<String>,
    abc: Option<&[u8]>,
    qualify: &Qualify<'_>,
    debug: bool,
    chain_bases: &[String],
) -> Vec<String> {
    let mut covered: HashSet<String> = pres.iter().cloned().collect();
    // Implicit top-level names are never per-use edges, however they
    // arrived (driver imports or ABC newcomers); `getDefinitionByName`
    // likewise in SystemManager subclasses (measured reference behavior).
    let sm_subclass = pres.iter().any(|pre| is_loader_base(pre));
    requires.retain(|dep| !is_implicit_dep(&flex_linker::fold_qname(dep), sm_subclass, debug));
    covered.extend(requires.iter().cloned());
    // Emitter-spliced base ancestors are not per-use edges (only the `pre`).
    let mut ancestors: HashSet<String> = pres
        .iter()
        .flat_map(|pre| {
            flex_compiler_core::abc_emit::playerglobal_ancestors(&pre.replace(':', "."))
        })
        .collect();
    ancestors.extend(super::super::report_local::chain_ancestors(chain_bases));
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
                    // Implicit top-level names are never per-use edges.
                    if is_implicit_dep(&folded, sm_subclass, debug) {
                        None
                    } else {
                        Some(folded.clone())
                    }
                } else {
                    None
                }
            } else {
                qualify_bare_newcomer(&folded, qualify)
            };
            if let Some(id) = qualified {
                // Implicit top-level names are never per-use edges, however
                // they qualified (bare or dotted); without this the ABC
                // newcomer loop re-adds what the `requires` filter dropped.
                if is_implicit_dep(&flex_linker::fold_qname(&id), sm_subclass, debug) {
                    continue;
                }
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

/// Top-level names with no pool-newcomer edge: primitives are signature/coercion-only in the pool; `XML`/`XMLList` literals construct without a source reference (explicit uses arrive via the driver census).
const PRIMITIVE_VALUE_TYPES: &[&str] = &[
    "String", "int", "uint", "Number", "Boolean", "XML", "XMLList",
];

/// Qualify one bare per-use name: import scope, linked set, package
/// index, then the player-context fallback (top-level builtins like
/// `Error`/`Object`/`AS3`/`trace` resolve there; anything else bare
/// never does and is dropped).
pub(super) fn qualify_bare_newcomer(folded: &str, qualify: &Qualify<'_>) -> Option<String> {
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
