//! `MxmlScanner` port: CDATA / comment / general-reference event
//! handling extracted from `tokenize.rs` (one helper per SAX event
//! kind, mirroring the scanner's handler methods).

use quick_xml::events::BytesCData;

use super::scan::push_text_segment;
use super::{ParseError, Tok};

/// CDATA section handling: prolog/misc position errors
/// (`XMLDocumentScannerMMImpl.java:1270-1287` trailing section),
/// invalid-character scan, then the text token (which begins at
/// the `<` of `<![CDATA[`).
#[expect(
    clippy::too_many_arguments,
    reason = "one parameter per SAX event field/state"
)]
pub(crate) fn cdata_block(
    source: &str,
    end: usize,
    content_start: usize,
    text: &BytesCData<'_>,
    depth: usize,
    seen_open: bool,
    toks: &mut Vec<Tok>,
    last_text: &mut Option<(bool, usize)>,
) -> Result<(), ParseError> {
    if depth == 0 {
        // CDATA markup in Misc: before the root it is
        // `MarkupNotRecognizedInProlog`, after the root the misc
        // scanner expects a comment (`XMLDocumentScannerMMImpl.java:1270-1287`).
        let message = if seen_open {
            "Comment must start with \"<!--\".".to_string()
        } else {
            "The markup in the document preceding the root element must be well-formed.".to_string()
        };
        let offset = content_start.saturating_sub(7);
        let (line, col) = super::checks::position_after(source, offset);
        return Err(ParseError::ScannerError {
            message,
            line,
            col,
            colon: false,
        });
    }
    if let Some(error) =
        super::refs::scan_invalid_chars(source, content_start, end.saturating_sub(3))
    {
        return Err(error);
    }
    // The CDATA token begins at its `<` (`<![CDATA[`).
    let (line, col) = super::checks::position_after(source, content_start.saturating_sub(9));
    push_text_segment(
        toks,
        last_text,
        text.xml_content(quick_xml::XmlVersion::Implicit1_0)
            .into_owned(),
        true,
        line,
        col,
    );
    Ok(())
}

/// Comment handling: `--` inside the comment body is fatal.
pub(crate) fn comment_block(
    source: &str,
    end: usize,
    content_start: usize,
) -> Result<(), ParseError> {
    let content_end = end.saturating_sub(3);
    if let Some(rel) = source
        .get(content_start + 4..content_end)
        .and_then(|s| s.find("--"))
    {
        let offset = content_start + 4 + rel + 2;
        let (line, col) = super::checks::position_after(source, offset);
        return Err(ParseError::ScannerError {
            message: "The string \"--\" is not permitted within comments.".to_string(),
            line,
            col,
            colon: false,
        });
    }
    Ok(())
}

/// General-reference handling: quick-xml delivers everything
/// between `&` and `;` as one name — including names with spaces
/// (`& b;`) and invalid character references (`&#xZZ;`): the
/// Xerces reference rules arbitrate all of them. Returns the
/// decoded text to emit.
pub(crate) fn reference_text(source: &str, start: usize, name: &str) -> Result<String, ParseError> {
    super::refs::parse_reference(source, start)?;
    Ok(match name {
        "amp" => "&".to_string(),
        "lt" => "<".to_string(),
        "gt" => ">".to_string(),
        "quot" => "\"".to_string(),
        "apos" => "'".to_string(),
        _ => {
            // A validated character reference (`#…`).
            let rest = name.strip_prefix('#').unwrap_or_default();
            let (radix, digits) = match rest.strip_prefix('x') {
                Some(hex) => (16, hex),
                None => (10, rest),
            };
            u32::from_str_radix(digits, radix)
                .ok()
                .and_then(char::from_u32)
                .map_or_else(String::new, |c| c.to_string())
        }
    })
}
