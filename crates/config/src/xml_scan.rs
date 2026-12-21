//! Tolerant quick-xml scans over config-shaped fragments.
//!
//! One shared replacement for the hand-rolled `str::find` tag
//! scanners that used to be copied per crate (`tag_values` /
//! `single_tag` / `section_block` shapes). The semantics kept from
//! those scanners, deliberately:
//!
//! - Values are the raw input slices between the open tag's `>`
//!   and the first matching end tag (nested markup, entities and
//!   CDATA text stay verbatim; nothing is unescaped), then
//!   trimmed; empty values are dropped by [`tag_values`].
//! - The first end tag with the element name closes a block,
//!   even when same-name elements nest inside it.
//! - An unclosed trailing block is discarded and ends the scan;
//!   a syntax error also ends the scan (values already collected
//!   are kept). Empty (`<tag/>`) elements are reported by
//!   [`element_blocks`]; [`tag_values`]/[`section_block`] skip
//!   them.
//! - Tag names match exactly (no namespace resolution, no
//!   prefix matching: `<frame` never matches `<frames>`).
//! - Comments, PIs, declarations and CDATA are structure, not
//!   text: tags inside them are never matched. Callers that
//!   pre-strip comments keep their strip pass, so value slices
//!   still exclude comment text exactly as before.

use std::ops::Range;

use quick_xml::events::Event;
use quick_xml::reader::Reader;

/// One element occurrence found by [`element_blocks`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// Byte offset of the element's `<`.
    pub start: usize,
    /// Byte range of the raw body between `>` and the matching
    /// end tag (empty range for empty elements).
    pub body: Range<usize>,
    /// Raw attribute text after the tag name (leading space and
    /// all, as written; empty elements keep their trailing `/`).
    pub attrs: String,
    /// `true` for `<tag/>` empty elements.
    pub empty: bool,
}

/// All `<name …>…</name>` and `<name …/>` blocks in `text`, in
/// document order. See the module docs for the tolerance rules.
#[must_use]
pub fn element_blocks(text: &str, name: &str) -> Vec<Block> {
    let mut reader = Reader::from_str(text);
    // The old scanners closed a block on the first literal
    // `</name>` regardless of nesting errors; keep that here
    // instead of quick-xml's checked end names.
    reader.config_mut().check_end_names = false;
    let mut blocks = Vec::new();
    'outer: loop {
        let event_start = byte_pos(&reader);
        match reader.read_event() {
            Ok(Event::Start(e)) if e.name().as_ref() == name => {
                let attrs = raw_attrs(&e, name.len());
                let body_start = byte_pos(&reader);
                loop {
                    let end_start = byte_pos(&reader);
                    match reader.read_event() {
                        Ok(Event::End(en)) if en.name().as_ref() == name => {
                            blocks.push(Block {
                                start: event_start,
                                body: body_start..end_start,
                                attrs,
                                empty: false,
                            });
                            continue 'outer;
                        }
                        Ok(Event::Eof) | Err(_) => break 'outer,
                        Ok(_) => {}
                    }
                }
            }
            Ok(Event::Empty(e)) if e.name().as_ref() == name => {
                let at = byte_pos(&reader);
                blocks.push(Block {
                    start: event_start,
                    body: at..at,
                    attrs: raw_attrs(&e, name.len()),
                    empty: true,
                });
            }
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    blocks
}

fn byte_pos(reader: &Reader<&[u8]>) -> usize {
    usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX)
}

fn raw_attrs(e: &quick_xml::events::BytesStart<'_>, name_len: usize) -> String {
    e[name_len..].to_string()
}

/// All trimmed, non-empty `<tag>value</tag>` contents in `text`
/// (attributes on the open tag tolerated).
#[must_use]
pub fn tag_values(text: &str, tag: &str) -> Vec<String> {
    let mut out = Vec::new();
    for block in element_blocks(text, tag) {
        if block.empty {
            continue;
        }
        let value = text[block.body].trim();
        if !value.is_empty() {
            out.push(value.to_string());
        }
    }
    out
}

/// First `<tag>value</tag>` in `text`, or `None`.
#[must_use]
pub fn single_tag(text: &str, tag: &str) -> Option<String> {
    tag_values(text, tag).into_iter().next()
}

/// Raw body of the first non-empty `<section …>…</section>` block
/// in `text`, or `None`.
#[must_use]
pub fn section_block(text: &str, section: &str) -> Option<String> {
    element_blocks(text, section)
        .into_iter()
        .find(|block| !block.empty)
        .map(|block| text[block.body].to_string())
}

/// Raw bodies (and blocks) of every non-empty
/// `<section …>…</section>` block in `text`, in document order.
#[must_use]
pub fn section_blocks(text: &str, section: &str) -> Vec<Block> {
    element_blocks(text, section)
        .into_iter()
        .filter(|block| !block.empty)
        .collect()
}
