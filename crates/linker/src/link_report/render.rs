//! `link_report::render`: split from `link_report.rs`.

use ash_doc_ir::{Doc, RenderOptions};
use ash_print::xml::{XmlPrintOptions, element_doc, empty_element_doc};

use super::{LinkReport, ReportScript, ordered_unique, sorted_unique};
use crate::FrameworkScript;

/// One composed report document fragment.
pub(crate) type Tokens = Doc;

fn options() -> XmlPrintOptions {
    // The `DependencyWalker.dump` byte shape: ` />` self-close
    // spacing, 2-space indentation (applied by
    // [`format_link_report_xml`]).
    let mut options = XmlPrintOptions::standalone();
    options.empty_element_space = true;
    options
}

/// Paired report element over an already-built body fragment.
pub(crate) fn elem(name: &str, attrs: &[(&str, &str)], body: Tokens) -> Tokens {
    element_doc(name, attrs, body, &options())
}

/// Self-closing report element.
pub(crate) fn empty_elem(name: &str, attrs: &[(&str, &str)]) -> Tokens {
    empty_element_doc(name, attrs, &options())
}

/// Render report fragments with 2-space indentation and a
/// trailing newline (the manual renderer's shape).
pub(crate) fn format_link_report_xml(tokens: &Tokens) -> String {
    let mut out = tokens.render(&RenderOptions {
        indent_width: 2,
        max_width: usize::MAX,
        ..RenderOptions::default()
    });
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Indented child lines for an element body: one rendered line
/// per child, closing tag back at the parent level. An empty
/// child list renders a single blank-ish line break
/// (whitespace-only).
pub(crate) fn indented_lines(children: Vec<Tokens>) -> Tokens {
    let children: Vec<Tokens> = children
        .into_iter()
        .filter(|child| !child.is_empty())
        .collect();
    if children.is_empty() {
        return Doc::hardline();
    }
    let mut inner = Vec::with_capacity(children.len() * 2);
    for child in children {
        inner.push(Doc::hardline());
        inner.push(child);
    }
    Doc::concat([Doc::indent(Doc::concat(inner)), Doc::hardline()])
}

/// Report form of an SWC location: the location path as recorded,
/// matching Java `SwcScript.getSwcLocation()` which `SwcScript.toString()`
/// embeds verbatim
/// (`flex2/compiler/swc/SwcScript.java:83-86,154-174`); the
/// reference link report therefore carries the full SWC path. Comparison
/// normalizers (`normalize_link_report`, the fabricated Python canon)
/// reduce machine-specific prefixes.
#[must_use]
pub fn report_location_name(location: &str) -> String {
    location.to_string()
}

/// Minimal XML attribute/element escaping for report ids and paths
/// (`&`, `<`, `>`, `"`, `'`; report ids otherwise use only `[A-Za-z0-9_$.:]`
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
/// emits none). Built with the shared XML printer; attribute
/// values escape through the printer (`&`/`<`/`>`/`"` plus
/// tab/newline/CR entities; `'` stays raw inside double quotes —
/// the manual renderer's `&apos;` form parsed to the same values).
#[must_use]
pub fn render_link_report(report: &LinkReport) -> String {
    let mut scripts = report.scripts.clone();
    scripts.sort_by(|a, b| a.name.cmp(&b.name));
    let mut script_tokens = Vec::new();
    for script in &scripts {
        let mut children = Vec::new();
        for def in sorted_unique(script.defs.iter().cloned()) {
            children.push(empty_elem("def", &[("id", def.as_str())]));
        }
        // Every element kind renders sorted: the reference order is
        // incidental hash iteration, not a report contract (batch 1 of
        // `plan-parity-phaseout.md`); the harness sorts runs both sides.
        for pre in sorted_unique(script.pres.iter().cloned()) {
            children.push(empty_elem("pre", &[("id", pre.as_str())]));
        }
        for dep in sorted_unique(script.deps.iter().cloned()) {
            children.push(empty_elem("dep", &[("id", dep.as_str())]));
        }
        let (modtime, size, optimized_size) = (
            script.modtime.to_string(),
            script.size.to_string(),
            script.optimized_size.to_string(),
        );
        script_tokens.push(elem(
            "script",
            &[
                ("name", script.name.as_str()),
                ("mod", modtime.as_str()),
                ("size", size.as_str()),
                ("optimizedsize", optimized_size.as_str()),
            ],
            indented_lines(children),
        ));
    }
    let mut external_children = Vec::new();
    for ext in sorted_unique(report.externals.iter().cloned()) {
        external_children.push(empty_elem("ext", &[("id", ext.as_str())]));
    }
    for id in sorted_unique(report.missing.iter().cloned()) {
        external_children.push(empty_elem("missing", &[("id", id.as_str())]));
    }
    let tokens = elem(
        "report",
        &[],
        indented_lines(vec![
            elem("scripts", &[], indented_lines(script_tokens)),
            elem("external-defs", &[], indented_lines(external_children)),
        ]),
    );
    format_link_report_xml(&tokens)
}

/// Prerequisites in catalog (recorded) order, deduped. Rendering sorts
/// them; the stored order only needs to be deterministic.
fn pres_order(prereqs: &[String]) -> Vec<String> {
    ordered_unique(prereqs.iter().cloned())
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
/// class→symbol→class hop) are a gap: [`ash_swc::SwcContext::symbol_closure_for_def`]
/// only offers the library-wide SymbolClass superset, which would flood
/// every script's deps, so it is not unioned here.
#[must_use]
pub fn framework_script_report(
    script: &FrameworkScript,
    ctx: &ash_swc::SwcContext,
) -> ReportScript {
    let mut defs = script.defs.clone();
    defs.sort();
    // Full SWC location, matching Java `SwcScript.toString()` which
    // renders `getSwcLocation() + "(" + defs + ")"`
    // (`flex2/compiler/swc/SwcScript.java:154-174`).
    let name = format!(
        "{}({})",
        report_location_name(&script.swc_location),
        defs.join(", ")
    );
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
    let pres = pres_order(&prereqs);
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
