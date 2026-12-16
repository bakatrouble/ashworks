//! Text/JSON rendering for SWC dumps and diffs. Library payloads
//! reuse the SWF dump builders (`dump` module) for their header,
//! ABC-unit lines, and JSON form.

use std::fmt::Write as _;

use flex_swc::SwcCatalog;

use crate::diff::DiffReport;
use crate::diff_render::{body_line, divergence_line};
use crate::dump::{abc_header_line, header_lines};
use crate::model::ParsedSwf;
use crate::swc::{LibraryDiffKind, ParsedSwc, SwcDiffReport};

fn catalog_summary_lines(catalog: &SwcCatalog) -> String {
    let mut out = String::new();
    let v = &catalog.versions;
    let _ = writeln!(
        out,
        "versions: swc={} flex={} build={} minimum={}",
        v.lib_version.as_deref().unwrap_or("-"),
        v.flex_version.as_deref().unwrap_or("-"),
        v.flex_build.as_deref().unwrap_or("-"),
        v.minimum_version.as_deref().unwrap_or("-")
    );
    let f = &catalog.features;
    let _ = writeln!(
        out,
        "features: debug={} script_deps={} external_deps={} components={} files={}",
        f.debug, f.script_deps, f.external_deps, f.components, f.files
    );
    let _ = writeln!(
        out,
        "components: {} libraries: {} files: {} scripts: {} defs: {}",
        catalog.components.len(),
        catalog.libraries.len(),
        catalog.files.len(),
        catalog.script_count(),
        catalog.def_count()
    );
    let mut components: Vec<_> = catalog.components.values().collect();
    components.sort_by(|x, y| x.class_name.cmp(&y.class_name));
    for component in components {
        let _ = writeln!(
            out,
            "  component {} name={} uri={}",
            component.class_name,
            component.name.as_deref().unwrap_or("-"),
            component.uri.as_deref().unwrap_or("-")
        );
    }
    let mut libraries: Vec<_> = catalog.libraries.values().collect();
    libraries.sort_by(|x, y| x.path.cmp(&y.path));
    for library in libraries {
        let _ = writeln!(
            out,
            "  library {} scripts={} externs={} metadata={} digests={}",
            library.path,
            library.scripts.len(),
            library.externs.len(),
            library.metadata.len(),
            library.digests.len()
        );
        for digest in &library.digests {
            let _ = writeln!(
                out,
                "    digest {} signed={} value={}",
                digest.digest_type, digest.signed, digest.value
            );
        }
    }
    out
}

fn library_summary_lines(swf: &ParsedSwf, label: &str) -> String {
    let mut out = header_lines(swf, label);
    let _ = writeln!(out, "tags: {}", swf.tags.len());
    for (_, reference) in swf.abc_units() {
        out.push_str(&abc_header_line(reference));
    }
    out
}

/// Render a SWC dump as text.
#[must_use]
pub fn render_dump_text(swc: &ParsedSwc) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "swc: {}", swc.label);
    let _ = writeln!(
        out,
        "file_length: {} entries: {}",
        swc.file_length,
        swc.entries.len()
    );
    out.push_str("entries:\n");
    for entry in &swc.entries {
        let _ = writeln!(
            out,
            "  {} size={} compressed={} compression={}",
            entry.name,
            entry.size,
            entry
                .compressed_size
                .map_or_else(|| "-".to_owned(), |s| s.to_string()),
            entry.compression
        );
    }
    match (&swc.catalog, &swc.catalog_error) {
        (Some(catalog), _) => {
            out.push_str("catalog: ok\n");
            out.push_str(&catalog_summary_lines(catalog));
        }
        (None, Some(error)) => {
            let _ = writeln!(out, "catalog: error: {error}");
        }
        (None, None) => out.push_str("catalog: missing\n"),
    }
    for library in &swc.libraries {
        match (&library.swf, &library.error) {
            (Some(swf), _) => {
                let _ = writeln!(out, "library {}:", library.path);
                out.push_str(&library_summary_lines(
                    swf,
                    &format!("{}:{}", swc.label, library.path),
                ));
            }
            (None, Some(error)) => {
                let _ = writeln!(out, "library {}: error: {error}", library.path);
            }
            (None, None) => {
                let _ = writeln!(out, "library {}: missing", library.path);
            }
        }
    }
    out
}

pub(crate) fn library_diff_headline(kind: &LibraryDiffKind) -> String {
    match kind {
        LibraryDiffKind::Equal => "equal".to_owned(),
        LibraryDiffKind::Different(report) => different_headline(report),
        LibraryDiffKind::MissingFirst => "missing_in_a".to_owned(),
        LibraryDiffKind::MissingSecond => "missing_in_b".to_owned(),
        LibraryDiffKind::ParseFailedFirst(error) => format!("a_parse_error={error}"),
        LibraryDiffKind::ParseFailedSecond(error) => format!("b_parse_error={error}"),
        LibraryDiffKind::ParseFailedBoth(first, second) => {
            format!("a_parse_error={first} b_parse_error={second}")
        }
    }
}

fn different_headline(report: &DiffReport) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(header) = &report.header_divergence {
        parts.push(divergence_line(header));
    }
    if let Some(first) = &report.first_divergence {
        parts.push(divergence_line(first));
    }
    for unit in &report.abc_diffs {
        if let Some(body) = &unit.first_differing_body {
            parts.push(format!("abc{} {}", unit.unit, body_line(body).trim()));
            break;
        }
    }
    if parts.is_empty() {
        parts.push("differs".to_owned());
    }
    parts.join("; ")
}

/// Render a SWC diff report as text.
#[must_use]
pub fn render_diff_text(report: &SwcDiffReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "equal: {}", report.equal);
    let _ = writeln!(
        out,
        "a: {} entries={} libraries={}",
        report.a_label, report.a_entries, report.a_libraries
    );
    let _ = writeln!(
        out,
        "b: {} entries={} libraries={}",
        report.b_label, report.b_entries, report.b_libraries
    );
    match &report.catalog_divergence {
        Some(div) => {
            let _ = writeln!(out, "catalog: DIFFERS {div}");
        }
        None => out.push_str("catalog: equal\n"),
    }
    match &report.entry_divergence {
        Some(div) => {
            let _ = writeln!(out, "entries: DIFFERS {div}");
        }
        None => out.push_str("entries: equal\n"),
    }
    let _ = writeln!(out, "libraries: {}", report.libraries.len());
    for library in &report.libraries {
        let _ = writeln!(
            out,
            "  {}: {}",
            library.path,
            library_diff_headline(&library.kind)
        );
    }
    out
}
