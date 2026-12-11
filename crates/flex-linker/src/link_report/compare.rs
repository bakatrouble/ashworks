//! `link_report::compare`: split from `link_report.rs`.

/// Comparison fidelity.
///
/// `Structural` tolerates exactly the [`REPORT_ALLOW_LIST`] entries and
/// nothing else; `Exact` tolerates nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportFidelity {
    /// Byte-identical after normalization (mod/size/optimizedsize included).
    Exact,
    /// Like `Exact`, except the allow-listed `optimizedsize` attribute is
    /// ignored (the no-optimizer gap: `optimizedsize == size` everywhere).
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
    "no adobe.abc.GlobalOptimizer port yet: optimizedsize == size on every \
     script, while the reference optimizer shrinks each one \
     (e.g. 1133 -> 321). Recorded per script, tolerated by name only.",
)];

/// Parsed report used by [`first_divergence`] (quick-xml, no DOM crate).
#[derive(Debug, Default)]
struct ParsedReport {
    scripts: std::collections::BTreeMap<String, ParsedScript>,
    externals: Vec<String>,
    missing: Vec<String>,
}

#[derive(Debug, Default)]
struct ParsedScript {
    size: String,
    optimized_size: String,
    defs: Vec<String>,
    pres: Vec<String>,
    deps: Vec<String>,
}

/// Unescape one raw attribute value.
fn unescape_attr(raw: &str) -> Result<String, String> {
    match quick_xml::escape::unescape(raw) {
        Ok(unescaped) => Ok(unescaped.into_owned()),
        Err(e) => Err(e.to_string()),
    }
}

/// Parse one `<script ...>` start tag into its name plus an empty script.
fn parse_script_start(
    e: &quick_xml::events::BytesStart<'_>,
) -> Result<(String, ParsedScript), String> {
    let mut name = None;
    let mut size = String::new();
    let mut optimized = String::new();
    for attr in e.attributes() {
        let attr = attr.map_err(|e| e.to_string())?;
        let val = unescape_attr(&attr.value)?;
        match attr.key.as_ref() {
            "name" => name = Some(val),
            "size" => size = val,
            "optimizedsize" => optimized = val,
            _ => {}
        }
    }
    let name = name.ok_or_else(|| "script without name".to_string())?;
    Ok((
        name,
        ParsedScript {
            size,
            optimized_size: optimized,
            ..ParsedScript::default()
        },
    ))
}

/// Read the `id` off one `<def/>`-style empty tag (missing → empty).
fn parse_empty_id(e: &quick_xml::events::BytesStart<'_>) -> Result<String, String> {
    let mut id: Option<String> = None;
    for attr in e.attributes() {
        let attr = attr.map_err(|e| e.to_string())?;
        if attr.key.as_ref() == "id" {
            id = Some(unescape_attr(&attr.value)?);
        }
    }
    Ok(id.unwrap_or_default())
}

/// Fold one empty `<def/>`/`<pre/>`/`<dep/>`/`<ext/>`/`<missing/>` tag
/// into the open script (or the report's externals).
fn push_empty_element(
    current: &mut Option<(String, ParsedScript)>,
    report: &mut ParsedReport,
    in_externals: bool,
    tag: &str,
    id: String,
) {
    match tag {
        "def" => {
            if let Some((_, s)) = current.as_mut() {
                s.defs.push(id);
            }
        }
        "pre" => {
            if let Some((_, s)) = current.as_mut() {
                s.pres.push(id);
            }
        }
        "dep" => {
            if let Some((_, s)) = current.as_mut() {
                s.deps.push(id);
            }
        }
        "ext" if in_externals => report.externals.push(id),
        "missing" if in_externals => report.missing.push(id),
        _ => {}
    }
}

fn parse_report(text: &str) -> Result<ParsedReport, String> {
    use quick_xml::events::Event;
    use quick_xml::reader::Reader;
    let mut reader = Reader::from_str(text);
    let mut report = ParsedReport::default();
    let mut current: Option<(String, ParsedScript)> = None;
    let mut in_scripts = false;
    let mut in_externals = false;
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Start(e) => match e.name().as_ref() {
                "scripts" => in_scripts = true,
                "external-defs" => in_externals = true,
                "script" if in_scripts => {
                    current = Some(parse_script_start(&e)?);
                }
                _ => {}
            },
            Event::Empty(e) => {
                let tag = e.name();
                let id = parse_empty_id(&e)?;
                push_empty_element(&mut current, &mut report, in_externals, tag.as_ref(), id);
            }
            Event::End(e) => match e.name().as_ref() {
                "script" => {
                    if let Some((name, mut script)) = current.take() {
                        script.defs.sort();
                        script.pres.sort();
                        script.deps.sort();
                        report.scripts.insert(name, script);
                    }
                }
                "scripts" => in_scripts = false,
                "external-defs" => in_externals = false,
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    report.externals.sort();
    report.missing.sort();
    Ok(report)
}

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
