//! quick-xml scanner-failure translation to Xerces wording
//! (`normalize_xml_error` and friends): the tokenize loop hands a
//! failed region here and gets the reference diagnostic back.

use std::collections::HashSet;

use super::ParseError;
use super::checks::{position_after, tag_position};
use super::lexstate::find_tag_start;
use super::refs::scan_text_region;
use super::tagcheck::scan_start_tag;

fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

/// `</name …>`: only whitespace may follow the name before `>`
/// (`ETagUnterminated`, `XMLMessages.properties`).
pub(super) fn end_tag_error(source: &str, region_start: usize, end: usize) -> Option<ParseError> {
    let bytes = source.as_bytes();
    let mut i = find_tag_start(source, region_start, end);
    if bytes.get(i) != Some(&b'<') || bytes.get(i + 1) != Some(&b'/') {
        return None;
    }
    i += 2;
    let name_start = i;
    while i < end && !is_ws(bytes[i]) && bytes[i] != b'>' {
        i += 1;
    }
    // quick-xml's end-tag name runs to the `>`, so the qualified name
    // for the message comes from the source slice itself.
    let name = &source[name_start..i];
    while i < end && is_ws(bytes[i]) {
        i += 1;
    }
    if i < end && bytes[i] != b'>' {
        let (line, col) = position_after(source, i);
        return Some(ParseError::ScannerError {
            message: format!(
                "The end-tag for element type \"{name}\" must end with a '>' delimiter."
            ),
            line,
            col,
            colon: false,
        });
    }
    None
}

/// A reserved-target PI (`<?xml …?>`) anywhere but offset 0, which the
/// `Event::Decl` path handles: `WhitespaceBeforePI` at the character
/// just past the `xml` target (`InterfaceCompiler.java:610-616`).
pub(super) fn xml_pi_error(source: &str, region_start: usize, end: usize) -> Option<ParseError> {
    let bytes = source.as_bytes();
    let slice = source.get(region_start..end)?;
    let lt = region_start + slice.find("<?")?;
    let mut i = lt + 2;
    while i < end && !is_ws(bytes[i]) && bytes[i] != b'?' {
        i += 1;
    }
    if source[lt + 2..i].eq_ignore_ascii_case("xml") {
        let (line, col) = position_after(source, i);
        return Some(ParseError::WhitespaceBeforePi { line, col });
    }
    None
}

fn eof_structures_at(source: &str) -> ParseError {
    let (line, col) = position_after(source, source.len());
    ParseError::ScannerError {
        message: "XML document structures must start and end within the same entity.".to_string(),
        line,
        col,
        colon: false,
    }
}

/// Normalize a quick-xml scanner failure to the Xerces wording the
/// reference reports (`Grammar.jj` parity map in
/// `docs/workflow/spike-mxml-gen.md` §10.3), in document order over the
/// failed region: start-tag faults rescan the tag, mismatched end tags
/// become `MismatchedEnd`, EOF inside a construct is the structures
/// fatal, a stray end tag is misc markup, and character-data faults
/// (stray `<`, references, invalid characters) rescan the text.
/// Anything else stays a passthrough `Xml` error.
#[allow(
    clippy::too_many_arguments,
    reason = "scanner state (region, depth, root seen, bound prefixes) threads through the fault translation"
)]
pub(super) fn normalize_xml_error(
    message: String,
    source: &str,
    end: usize,
    region_start: usize,
    depth: usize,
    seen_open: bool,
    bound: &HashSet<String>,
) -> ParseError {
    if let Some((expected, found)) = mismatched_tags(&message) {
        // Xerces locates the error at the end-tag name (just past `</`
        // of the offending tag, the last `<` before the error offset).
        let (line, col) = tag_position(source, end);
        return ParseError::MismatchedEnd {
            expected,
            found,
            line,
            col: col.saturating_add(2),
        };
    }
    // quick-xml's buffer position at a failed event can undershoot the
    // fault (it points back at the failed chunk), so the rescans run
    // over the whole unconsumed remainder: quick-xml stopped at the
    // first fault, and both rescans report their first fault in
    // document order.
    let scan_end = source.len();
    if depth > 0
        && let Some(error) = scan_text_region(source, region_start, scan_end, true)
    {
        return error;
    }
    let lt = find_tag_start(source, region_start, scan_end);
    if source.as_bytes().get(lt) == Some(&b'<')
        && !matches!(
            source.as_bytes().get(lt + 1),
            Some(b'/') | Some(b'!') | Some(b'?')
        )
        && let Some(error) = scan_start_tag(source, lt, bound)
    {
        return error;
    }
    if message.contains("not found before end of input") {
        return eof_structures_at(source);
    }
    if message.contains("does not match any open tag") {
        let offset = lt + 1;
        let (line, col) = position_after(source, offset);
        return if seen_open && depth == 0 {
            ParseError::ScannerError {
                message:
                    "The markup in the document following the root element must be well-formed."
                        .to_string(),
                line,
                col,
                colon: true,
            }
        } else {
            ParseError::ScannerError {
                message:
                    "The markup in the document preceding the root element must be well-formed."
                        .to_string(),
                line,
                col,
                colon: false,
            }
        };
    }
    ParseError::Xml(message)
}

/// Extract `(expected, found)` qualified tag names from a quick-xml
/// `expected `</A>`, but `</B>` was found` message.
fn mismatched_tags(message: &str) -> Option<(String, String)> {
    let rest = message.split("expected `</").nth(1)?;
    let (expected, rest) = rest.split_once(">`")?;
    let rest = rest.split("but `</").nth(1)?;
    let (found, _) = rest.split_once(">`")?;
    if expected.is_empty() || found.is_empty() {
        return None;
    }
    Some((expected.to_string(), found.to_string()))
}
