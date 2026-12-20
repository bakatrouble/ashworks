//! `link_report::compare`: split from `link_report.rs`.

use super::parse::{ParsedScript, parse_report};

/// Comparison fidelity.
///
/// `Structural` tolerates exactly the [`REPORT_ALLOW_LIST`] entries and
/// nothing else; `Exact` tolerates nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportFidelity {
    /// Byte-identical after normalization (mod/size/optimizedsize included).
    Exact,
    /// Like `Exact`, except the allow-listed `optimizedsize` attribute is
    /// ignored (the partial optimizer gap: merged size vs reference optimizer).
    /// `size` values ARE compared — framework sizes come from the real
    /// `library.swf` ABC lengths and local sizes from the real unit ABCs.
    Structural,
}

/// Allow-listed link-report deviations: expected, documented, narrow.
///
/// Each entry is `(attribute, reason)`. [`ReportFidelity::Structural`]
/// tolerates exactly these attributes; every other byte must match. New
/// entries need a doc-note here plus the mechanism in the module docs —
/// never a blanket skip.
pub const REPORT_ALLOW_LIST: &[(&str, &str)] = &[(
    "optimizedsize",
    "optimizedsize comes from the partial abc merge optimizer, not the \
     reference GlobalOptimizer (e.g. 1133 -> 321 in the reference). \
     Recorded per script, tolerated by name only.",
)];

fn set_diff(expected: &[String], actual: &[String]) -> (Vec<String>, Vec<String>) {
    use std::collections::HashSet;
    let want: HashSet<&str> = expected.iter().map(String::as_str).collect();
    let got: HashSet<&str> = actual.iter().map(String::as_str).collect();
    let mut only_expected: Vec<String> = want.difference(&got).map(|s| (*s).to_string()).collect();
    let mut only_actual: Vec<String> = got.difference(&want).map(|s| (*s).to_string()).collect();
    only_expected.sort();
    only_actual.sort();
    (only_expected, only_actual)
}

fn summarize(items: &[String]) -> String {
    const CAP: usize = 8;
    if items.len() > CAP {
        format!("{}… (+{} more)", items[..CAP].join(", "), items.len() - CAP)
    } else {
        items.join(", ")
    }
}

/// `Some` divergence when two id-sets differ, naming the side each
/// extra id came from.
fn only_sides(
    want_label: &str,
    got_label: &str,
    only_want: &[String],
    only_got: &[String],
) -> Option<String> {
    if only_want.is_empty() && only_got.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    if !only_want.is_empty() {
        parts.push(format!("{want_label}: {}", summarize(only_want)));
    }
    if !only_got.is_empty() {
        parts.push(format!("{got_label}: {}", summarize(only_got)));
    }
    Some(parts.join("; "))
}

/// `Some` divergence when one script's sizes differ at `fidelity`.
fn size_divergence(
    name: &str,
    w: &ParsedScript,
    g: &ParsedScript,
    fidelity: ReportFidelity,
) -> Option<String> {
    if fidelity == ReportFidelity::Exact {
        if w.size != g.size || w.optimized_size != g.optimized_size {
            return Some(format!(
                "script \"{name}\" sizes differ: reference size={} optimizedsize={}, ours size={} optimizedsize={}",
                w.size, w.optimized_size, g.size, g.optimized_size
            ));
        }
    } else if w.size != g.size {
        // Structural tolerates exactly REPORT_ALLOW_LIST
        // (`optimizedsize`, the no-optimizer gap) — `size` must match.
        return Some(format!(
            "script \"{name}\" size differs: reference size={} (optimizedsize={}), ours size={} (optimizedsize={})",
            w.size, w.optimized_size, g.size, g.optimized_size
        ));
    }
    None
}

/// First divergence between two (already normalized + canonicalized)
/// link-reports, or `None` when they match at the requested fidelity.
/// Comparisons run in a fixed order — script inventory, then per-script
/// (`defs`, `pres`, `deps`, then `size`/`optimizedsize` for
/// [`ReportFidelity::Exact`]) in script-name order, then `external-defs` —
/// so the returned string pinpoints the first gap.
#[must_use]
pub fn first_divergence(expected: &str, actual: &str, fidelity: ReportFidelity) -> Option<String> {
    let want = parse_report(expected).map_err(|e| format!("reference unparseable: {e}"));
    let got = parse_report(actual).map_err(|e| format!("ours unparseable: {e}"));
    let (want, got) = match (want, got) {
        (Ok(w), Ok(g)) => (w, g),
        (Err(e), _) | (_, Err(e)) => return Some(e),
    };
    let want_names: Vec<String> = want.scripts.keys().cloned().collect();
    let got_names: Vec<String> = got.scripts.keys().cloned().collect();
    let (only_want, only_got) = set_diff(&want_names, &got_names);
    if let Some(detail) = only_sides("missing scripts", "extra scripts", &only_want, &only_got) {
        return Some(format!("script inventory differs: {detail}"));
    }
    for name in want_names {
        let w = &want.scripts[&name];
        let g = &got.scripts[&name];
        for (kind, wv, gv) in [
            ("defs", &w.defs, &g.defs),
            ("pres", &w.pres, &g.pres),
            ("deps", &w.deps, &g.deps),
        ] {
            let (only_want, only_got) = set_diff(wv, gv);
            if let Some(detail) =
                only_sides("only in reference", "only in ours", &only_want, &only_got)
            {
                return Some(format!("script \"{name}\" {kind} differ: {detail}"));
            }
        }
        if let Some(divergent) = size_divergence(&name, w, g, fidelity) {
            return Some(divergent);
        }
    }
    let (only_want, only_got) = set_diff(&want.externals, &got.externals);
    if let Some(detail) = only_sides("only in reference", "only in ours", &only_want, &only_got) {
        return Some(format!("external-defs differ: {detail}"));
    }
    let (only_want, only_got) = set_diff(&want.missing, &got.missing);
    if !only_want.is_empty() || !only_got.is_empty() {
        return Some(format!(
            "missing-defs differ: reference [{0}] vs ours [{1}]",
            summarize(&only_want),
            summarize(&only_got)
        ));
    }
    None
}
