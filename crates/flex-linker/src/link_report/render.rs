//! `link_report::render`: split from `link_report.rs`.
use super::{LinkReport, ReportScript, hashset_order, ordered_unique, sorted_unique};
use crate::FrameworkScript;
use std::fmt::Write as _;

/// Minimal XML attribute/element escaping for report ids and paths
/// (`&`, `<`, `>`, `"`, `'`; blessed ids otherwise use only `[A-Za-z0-9_$.:]`
/// but paths and generated names must survive verbatim).
#[must_use]
pub fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

/// Render [`LinkReport`] in `DependencyWalker.dump` byte shape (2-space
/// indent, ` />` self-close, trailing newline; no XML prolog — the reference
/// emits none).
#[must_use]
pub fn render_link_report(report: &LinkReport) -> String {
    let mut out = String::from("<report>\n  <scripts>\n");
    let mut scripts = report.scripts.clone();
    scripts.sort_by(|a, b| a.name.cmp(&b.name));
    for script in &scripts {
        let _ = writeln!(
            out,
            "    <script name=\"{}\" mod=\"{}\" size=\"{}\" optimizedsize=\"{}\">",
            escape_xml(&script.name),
            script.modtime,
            script.size,
            script.optimized_size
        );
        for def in sorted_unique(script.defs.iter().cloned()) {
            let _ = writeln!(out, "      <def id=\"{}\" />", escape_xml(&def));
        }
        // `pre` keeps the reference dump order (never sorted; the
        // harness only normalizes `<dep/>` runs) — see the two-level
        // bucket walk in `framework_script_report`.
        for pre in ordered_unique(script.pres.iter().cloned()) {
            let _ = writeln!(out, "      <pre id=\"{}\" />", escape_xml(&pre));
        }
        for dep in sorted_unique(script.deps.iter().cloned()) {
            let _ = writeln!(out, "      <dep id=\"{}\" />", escape_xml(&dep));
        }
        out.push_str("    </script>\n");
    }
    out.push_str("  </scripts>\n  <external-defs>\n");
    // Insertion order, not sorted: the reference dumps `extdefs` in
    // insertion order (load-time RSL externs first, then traverse), and
    // the harness does not normalize these lists.
    for ext in ordered_unique(report.externals.iter().cloned()) {
        let _ = writeln!(out, "    <ext id=\"{}\" />", escape_xml(&ext));
    }
    for id in ordered_unique(report.missing.iter().cloned()) {
        let _ = writeln!(out, "    <missing id=\"{}\" />", escape_xml(&id));
    }
    out.push_str("  </external-defs>\n</report>\n");
    out
}

/// Prerequisites in reference dump order (see `framework_script_report`):
/// dedup (catalog order), rotate `Object` last (interfaces insert
/// before the superclass for ABC-derived units), stable QName-bucket
/// walk at the `HashSet<Name>(2)` capacity ladder, then the
/// `HashSet<String>` bucket walk.
fn pres_dump_order(prereqs: &[String]) -> Vec<String> {
    let deduped = ordered_unique(prereqs.iter().cloned());
    let mut inserted: Vec<String> = deduped
        .iter()
        .filter(|p| p.as_str() != "Object")
        .cloned()
        .collect();
    inserted.extend(deduped.iter().filter(|p| p.as_str() == "Object").cloned());
    let n = inserted.len();
    let mut cap = 2usize;
    while n > (cap * 3) / 4 {
        cap *= 2;
    }
    let mask = u32::try_from(cap - 1).unwrap_or(u32::MAX);
    inserted.sort_by_key(|id| {
        let hash = super::qname_hash(id);
        (hash ^ (hash >> 16)) & mask
    });
    hashset_order(inserted, n)
}

/// Build a [`ReportScript`] for a linked framework script from the SWC
/// catalog data (`SwcScript.toString()` name shape, catalog `mod`,
/// real `library.swf` ABC length).
///
/// `pres` = catalog `type="i"` deps, `deps` = `n`/`s`/`e`/untyped deps
/// (union over every def of the winning script, deduped). The caller
/// post-processes: drops catalog edges into an unlinked world with
/// [`is_reportable_dep`] (dead-library pruning) and unions the
/// `[ResourceBundle]` edges from the script's ABC. Per-script
/// `DefineTag` symbol-closure deps (`SwcScript.getSymbolClasses`, the
/// class→symbol→class hop) are a gap: [`flex_swc::SwcContext::symbol_closure_for_def`]
/// only offers the library-wide SymbolClass superset, which would flood
/// every script's deps, so it is not unioned here.
pub fn framework_script_report(
    script: &FrameworkScript,
    ctx: &flex_swc::SwcContext,
) -> ReportScript {
    let mut defs = script.defs.clone();
    defs.sort();
    let name = format!("{}({})", script.swc_location, defs.join(", "));
    let mut modtime = 0i64;
    let mut prereqs = Vec::new();
    let mut dependencies = Vec::new();
    for id in &defs {
        let Some(hit) = ctx.lookup_def(id) else {
            continue;
        };
        // Same script, same catalog `mod`; first hit wins (all defs of one
        // script share the entry — a def won by another SWC never reaches
        // here because `FrameworkScript.defs` is the winner's own list).
        if modtime == 0 {
            modtime = hit.modtime;
        }
        if hit.script_name != script.script_name {
            continue;
        }
        for (id, ty) in &hit.deps {
            if ty.as_deref() == Some("i") {
                prereqs.push(id.clone());
            } else {
                dependencies.push(id.clone());
            }
        }
    }
    let size = script.abc.len() as u64;
    // Java dump order for prerequisites: `CULinkable.prereqs` is a
    // `HashSet<String>` filled from `unit.inheritance` (`HashSet<Name>`
    // with initial capacity 2), so the printed order is the String-
    // bucket walk whose tiebreak is the inheritance set's iteration:
    // QName buckets at the from-2 capacity ladder, insertion order
    // interfaces-before-superclass (`Object` last). Measured on
    // textLayout `ModelEdit` (IMemento before Object at colliding
    // String bucket 10) vs framework `IUIComponent` (Object first,
    // QName buckets 2 < 3 at capacity 4).
    let pres = pres_dump_order(&prereqs);
    ReportScript {
        name,
        modtime,
        size,
        optimized_size: size,
        defs,
        pres,
        deps: dependencies,
    }
}

/// Build a [`ReportScript`] for a compiled unit.
///
/// `pres` starts empty here: the caller recovers the inheritance split
/// with [`split_inheritance`] (bare-base/import pairing over the driver's
/// flat `dependencies`) and stores it on the returned script. `deps`
/// carries the driver's raw dependencies; non-`QName` import specs are
/// dropped at render time (see [`is_link_id`]). `size` is the real unit
/// ABC length (`unit.bytes`). `optimized_size` starts equal to `size` here;
/// the CLI report path overwrites it with the merged single-frame size.
#[must_use]
pub fn unit_script_report(
    name: &str,
    modtime: i64,
    size: u64,
    defs: &[String],
    dependencies: &[String],
) -> ReportScript {
    ReportScript {
        name: name.to_string(),
        modtime,
        size,
        optimized_size: size,
        defs: defs.to_vec(),
        pres: Vec::new(),
        deps: dependencies.to_vec(),
    }
}
