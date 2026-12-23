//! `link_report::why_linked::render`: plain-text rendering of a
//! [`super::WhyLinkedReport`].

use std::fmt::Write as _;

use super::{WhyChainLink, WhyLinkedEntry, WhyLinkedReport};

fn chain_text(chain: &[WhyChainLink]) -> String {
    let mut out = String::new();
    for (i, step) in chain.iter().enumerate() {
        if i > 0 {
            match &step.via_def {
                Some(via) => {
                    let _ = write!(out, " --[{via}]--> ");
                }
                None => out.push_str(" -> "),
            }
        }
        out.push_str(&step.script);
    }
    out
}

/// Render [`WhyLinkedReport`] as stable plain text: totals, per-root
/// attribution, then per-script size + pull chains.
#[must_use]
pub fn render_why_linked(report: &WhyLinkedReport) -> String {
    let mut out = format!(
        "why-linked scripts={} roots_inferred={} total_size={} total_optimized_size={}\n",
        report.entries.len(),
        report.roots_inferred,
        report.total_size,
        report.total_optimized_size
    );
    for root in &report.root_attribution {
        let _ = writeln!(
            out,
            "root {} scripts={} size={} optimized_size={} exclusive_size={}",
            root.root, root.scripts, root.size, root.optimized_size, root.exclusive_size
        );
    }
    for package in &report.packages {
        let _ = writeln!(
            out,
            "package {} scripts={} size={} optimized_size={}",
            if package.package.is_empty() {
                "(default)"
            } else {
                &package.package
            },
            package.scripts,
            package.size,
            package.optimized_size
        );
    }
    let mut sorted: Vec<&WhyLinkedEntry> = report.entries.iter().collect();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    for entry in sorted {
        let _ = writeln!(
            out,
            "script {} size={} optimized_size={} share={}.{}% defs=[{}]",
            entry.name,
            entry.size,
            entry.optimized_size,
            entry.share_permille / 10,
            entry.share_permille % 10,
            entry.defs.join(", ")
        );
        for (root, chain) in entry.roots.iter().zip(&entry.chains) {
            let _ = writeln!(out, "  root {}: {}", root, chain_text(chain));
        }
        if !entry.pulled_by.is_empty() {
            let _ = writeln!(out, "  pulled_by: {}", entry.pulled_by.join(", "));
        }
    }
    if !report.unreachable.is_empty() {
        let _ = writeln!(
            out,
            "unreachable_from_roots: {}",
            report.unreachable.join(", ")
        );
    }
    if !report.unknown_roots.is_empty() {
        let _ = writeln!(out, "unknown_roots: {}", report.unknown_roots.join(", "));
    }
    let _ = writeln!(
        out,
        "externals={} missing={}",
        report.externals.len(),
        report.missing.len()
    );
    out
}
