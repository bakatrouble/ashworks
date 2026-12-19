//! Local-script prerequisite finishing: synthesized loader edge
//! (split from [`super::report_parts`] for the layout cap).

/// The interface every reference-generated loader subclass implements.
const ISWF_CONTEXT: &str = "flashx.textLayout.compose:ISWFContext";

/// Promote ASC-graph-only inheritance edges (recorded `i`-kind driver
/// deps with no ABC trait — the bindable `IEventDispatcher` addition)
/// into the pres list; Java's inheritance set carries them, the
/// emitted traits do not.
pub(crate) fn promote_graph_pres(
    pres: &mut Vec<String>,
    driver_raw: &[String],
    dep_kinds: &[flex_ids::DepKinds],
) {
    for (index, id) in driver_raw.iter().enumerate() {
        let kinds = dep_kinds
            .get(index)
            .copied()
            .unwrap_or(flex_ids::DepKinds::NONE);
        if !kinds.contains(flex_ids::DepKinds::INHERITANCE) {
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
/// `movie::settings::is_generated_loader`) and drop non-link ids.
/// The stored sequence is the caller's recorded sequence; the
/// report renderer emits `pre` lines in its own sequence.
pub(crate) fn finish_pres(defs: &[String], pres: Vec<String>) -> Vec<String> {
    let mut pres = pres;
    let is_loader = defs
        .iter()
        .any(|d| super::super::movie::settings::is_generated_loader(d));
    if is_loader && !pres.iter().any(|id| id == ISWF_CONTEXT) {
        pres.push(ISWF_CONTEXT.to_string());
    }
    pres.into_iter()
        .filter(|id| flex_linker::is_link_id(id))
        .collect()
}
