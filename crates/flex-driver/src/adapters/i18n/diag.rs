//! `.properties` diagnostic rendering for the `I18nAdapter`:
//! `PropertyText`/`OrderedProperties`/`AtEmbed` log sites in
//! reference shape (see `docs/workflow/fabricated-i18n.md`).

use super::props::{ParsedProperties, PropDiag, PropValue};

use crate::{CompileError, Source};
use flex_as3::adapters::embed;
use flex_prelink::report;

/// Render `PropertyText`/`OrderedProperties` diagnostics in reference
/// shape. Returns the error to fail with, or the warning blocks to
/// record on the unit (`RemovedFromProperty`, flex2 mode only).
pub(super) fn prop_diagnostics(
    source: &Source,
    text: &str,
    parsed: &ParsedProperties,
) -> Result<Vec<String>, CompileError> {
    let path = embed::display_path(source);
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut errors = 0usize;
    for diag in &parsed.diags {
        match diag {
            PropDiag::MalformedEncoding(string) => {
                blocks.push(report::pathless_error(&format!(
                    "The encoding for the given string is malformed: {string}"
                )));
                errors += 1;
            }
            PropDiag::TruncatedUnescape(len) => {
                blocks.push(report::pathless_error(&format!(
                    "Index {len} out of bounds for length {len}"
                )));
                errors += 1;
            }
            PropDiag::InvalidClassReference(line) => {
                blocks.push(report::generic(
                    &path,
                    i32::try_from(*line).unwrap_or(i32::MAX),
                    false,
                    "Invalid ClassReference directive in resource bundle.  \
                     It must contain a single String parameter.",
                    &lines,
                ));
                errors += 1;
            }
            PropDiag::RemovedFromProperty(bad, prop_line) => {
                warnings.push(format!(
                    "Warning: '{bad}' can not be contained in a property and \
                     was removed from '{prop_line}'"
                ));
            }
        }
    }
    // `AtEmbed.create` for properties embeds (`PropertyText.java:241-254`):
    // an unresolvable source logs `InvalidEmbed` twice (tokenize
    // `AtEmbed.java:492-493` + `create(...):263`), a missing source
    // parameter once. Resolvable embeds keep the verbatim-text gap.
    if !parsed
        .diags
        .iter()
        .any(|d| matches!(d, PropDiag::TruncatedUnescape(_)))
    {
        for entry in &parsed.entries {
            if let PropValue::Embed(raw) = &entry.value {
                match embed_source(raw) {
                    Some(src) if embed_source_resolves(source, &src) => {}
                    Some(_) => {
                        let block = report::generic(
                            &path,
                            i32::try_from(entry.line).unwrap_or(i32::MAX),
                            false,
                            &format!(
                                "Invalid Embed directive in stylesheet - can't \
                                 resolve source '{raw}'."
                            ),
                            &lines,
                        );
                        blocks.push(block.clone());
                        blocks.push(block);
                        errors += 2;
                    }
                    None => {
                        blocks.push(report::generic(
                            &path,
                            i32::try_from(entry.line).unwrap_or(i32::MAX),
                            false,
                            &format!(
                                "Invalid Embed directive in stylesheet - can't \
                                 resolve source '{raw}'."
                            ),
                            &lines,
                        ));
                        errors += 1;
                    }
                }
            }
        }
    }
    if errors > 0 {
        return Err(CompileError::ReportedDiagnostics {
            source: source.name.clone(),
            body: report::join_blocks(&blocks),
            errors,
        });
    }
    Ok(warnings)
}

/// Extract the `source` parameter (or a lone positional string) from
/// an `Embed(...)` directive value (`AtEmbed.createResolved` subset).
fn embed_source(raw: &str) -> Option<String> {
    let quoted = |text: &str, from: usize| -> Option<String> {
        let start = text[from..].find('"')? + from;
        let mut out = String::new();
        let mut chars = text[start + 1..].chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => out.push(chars.next()?),
                '"' => return Some(out),
                _ => out.push(c),
            }
        }
        None
    };
    if let Some(at) = raw.find("source") {
        let after = &raw[at + "source".len()..];
        if let Some(eq) = after.find('=') {
            return quoted(after, eq + 1);
        }
    }
    quoted(raw, raw.find('(')? + 1)
}

fn embed_source_resolves(source: &Source, src: &str) -> bool {
    let clean = src.split('#').next().unwrap_or(src);
    let target = std::path::Path::new(clean);
    if target.is_absolute() {
        return target.exists();
    }
    let base = source
        .file_path
        .as_deref()
        .unwrap_or(std::path::Path::new(&source.name));
    base.parent().is_some_and(|dir| dir.join(target).exists()) || target.exists()
}
