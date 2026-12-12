//! Local-script prerequisite finishing: synthesized loader edge and
//! JDK8 HashSet `pre` order (split from [`super::report_parts`] for the
//! layout cap).

/// The interface every reference-generated loader subclass implements.
const ISWF_CONTEXT: &str = "flashx.textLayout.compose:ISWFContext";

/// Promote ASC-graph-only inheritance edges (recorded `i`-kind driver
/// deps with no ABC trait — the bindable `IEventDispatcher` addition)
/// into the pres list; Java's inheritance set carries them, the
/// emitted traits do not.
pub(crate) fn promote_graph_pres(
    pres: &mut Vec<String>,
    driver_raw: &[String],
    dep_kinds: &[String],
) {
    for (index, id) in driver_raw.iter().enumerate() {
        let kinds = dep_kinds.get(index).map_or("", String::as_str);
        if !kinds.contains('i') {
            continue;
        }
        let folded = flex_linker::fold_qname(id);
        if !pres.contains(&folded) {
            pres.push(folded);
        }
    }
}

/// Finish one local script's prerequisite list: synthesize the loader
/// `ISWFContext` edge our generated source omits (see
/// `movie::settings::is_generated_loader`), drop non-link ids, and order
/// by JDK8 `HashSet` bucket walk over the whole unfiltered set
/// (`CULinkable.prereqs` is a `java.util.HashSet<String>`).
pub(crate) fn finish_pres(defs: &[String], pres: Vec<String>) -> Vec<String> {
    let mut pres = pres;
    let is_loader = defs
        .iter()
        .any(|d| super::super::movie::settings::is_generated_loader(d));
    if is_loader && !pres.iter().any(|id| id == ISWF_CONTEXT) {
        pres.push(ISWF_CONTEXT.to_string());
    }
    let universe = pres.len();
    let pres: Vec<String> = pres
        .into_iter()
        .filter(|id| flex_linker::is_link_id(id))
        .collect();
    flex_linker::hashset_order(pres, universe)
}
