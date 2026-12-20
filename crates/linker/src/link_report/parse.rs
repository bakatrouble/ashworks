//! `link_report::parse`: the one link-report XML reader, shared by
//! [`super::first_divergence`] (string-field comparison) and the
//! public [`parse_link_report`] (typed [`super::LinkReport`] for
//! saved-report consumers such as why-linked). It reads exactly the
//! shape [`super::render_link_report`] writes — the Java-faithful
//! `DependencyWalker.dump` format — with quick-xml (no DOM crate).
//!
//! Strictness split: the shared walk keeps `size`/`optimizedsize` as
//! raw strings (comparison must see them verbatim); the public
//! conversion requires both to parse as `u64` because size attribution
//! consumes them, while `mod` is lenient (non-numeric → 0): harnesses
//! normalize it to `<MOD>` (see `normalize`) and no consumer of the
//! parsed report reads it. An unclosed `<script>` at EOF is an error
//! in both paths (previously the partial script was dropped silently).

use super::{LinkReport, ReportScript};

/// Failure to parse a saved link-report XML text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LinkReportParseError {
    /// Malformed XML, an unclosed `<script>`, or a non-numeric
    /// `size`/`optimizedsize` attribute (message names the script).
    #[error("invalid link report XML: {0}")]
    Invalid(String),
}

fn invalid(message: String) -> LinkReportParseError {
    LinkReportParseError::Invalid(message)
}

/// Parsed report used by [`first_divergence`] (quick-xml, no DOM crate).
#[derive(Debug, Default)]
pub(super) struct ParsedReport {
    pub(super) scripts: std::collections::BTreeMap<String, ParsedScript>,
    pub(super) externals: Vec<String>,
    pub(super) missing: Vec<String>,
}

#[derive(Debug, Default)]
pub(super) struct ParsedScript {
    pub(super) size: String,
    pub(super) modtime: String,
    pub(super) optimized_size: String,
    pub(super) defs: Vec<String>,
    pub(super) pres: Vec<String>,
    pub(super) deps: Vec<String>,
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
    let mut modtime = String::new();
    let mut optimized = String::new();
    for attr in e.attributes() {
        let attr = attr.map_err(|e| e.to_string())?;
        let val = unescape_attr(&attr.value)?;
        match attr.key.as_ref() {
            "name" => name = Some(val),
            "mod" => modtime = val,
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
            modtime,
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

pub(super) fn parse_report(text: &str) -> Result<ParsedReport, String> {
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
                // A childless script may be written self-closing
                // (`<script ... />`); it carries no def/pre/dep rows.
                if tag.as_ref() == "script" && in_scripts {
                    let (name, script) = parse_script_start(&e)?;
                    report.scripts.insert(name, script);
                } else {
                    let id = parse_empty_id(&e)?;
                    push_empty_element(&mut current, &mut report, in_externals, tag.as_ref(), id);
                }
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
    if let Some((name, _)) = &current {
        return Err(format!("unclosed <script> \"{name}\" at end of input"));
    }
    report.externals.sort();
    report.missing.sort();
    Ok(report)
}

fn parse_size(script: &str, attr: &str, raw: &str) -> Result<u64, LinkReportParseError> {
    raw.parse::<u64>()
        .map_err(|_| invalid(format!("script \"{script}\" {attr}=\"{raw}\" is not a u64")))
}

/// Parse a saved link-report XML text (the exact shape
/// [`super::render_link_report`] writes) into a typed
/// [`LinkReport`], for saved-report consumers such as why-linked.
///
/// Scripts come back sorted by name (the walk's map order) with
/// `defs`/`pres`/`deps` sorted — the same canonical order the
/// renderer emits, so `parse_link_report(render_link_report(r))`
/// preserves every field the renderer writes except that duplicate
/// ids inside one list collapse only where the renderer already
/// dedupes them. `size`/`optimizedsize` must parse as `u64`;
/// `mod` parses leniently (non-numeric, e.g. a harness-normalized
/// `<MOD>`, becomes 0). Malformed XML and an unclosed `<script>`
/// are errors, never partial results.
pub fn parse_link_report(text: &str) -> Result<LinkReport, LinkReportParseError> {
    let parsed = parse_report(text).map_err(invalid)?;
    let mut scripts = Vec::with_capacity(parsed.scripts.len());
    for (name, script) in parsed.scripts {
        scripts.push(ReportScript {
            modtime: script.modtime.parse().unwrap_or(0),
            size: parse_size(&name, "size", &script.size)?,
            optimized_size: parse_size(&name, "optimizedsize", &script.optimized_size)?,
            name,
            defs: script.defs,
            pres: script.pres,
            deps: script.deps,
        });
    }
    Ok(LinkReport {
        scripts,
        externals: parsed.externals,
        missing: parsed.missing,
    })
}
