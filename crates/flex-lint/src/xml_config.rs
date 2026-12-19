//! Shared pull-parser skeleton for the Royale-style XML
//! configuration documents: `aslint-config.xml` (this
//! crate's `lint_config_parse`) and `asformat-config.xml`
//! (`flex-format`'s `format_config`).
//!
//! Both documents mirror Royale's `FileConfigurator`
//! handler semantics — a root element, trimmed text chunks
//! per option element, `append` attribute validation,
//! line-numbered fatal problems — so the quick-xml event
//! loop, the line computation, and the `append` check are
//! single-sourced here (FLEX-306). Each schema keeps its
//! own state machine (via [`ConfigXmlHandler`]) and its
//! own error type/messages: the messages are part of the
//! `aslint`/`asformat` CLI contract and differ between the
//! two parsers, so callers map [`AppendProblem`] and the
//! `err` closure into their shapes.
//!
//! This is deliberately not `flex-config`'s loader: that
//! resolves the compiler `flex-config.xml` schema
//! (`Tracked` layering, different root/elements and error
//! shapes), which neither Royale lint/format document
//! matches. `asdoc`'s config already resolves through
//! `flex-config` (FLEX-306 assessment).

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

/// One problem found by [`check_append`], rendered by the
/// caller in its own error shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppendProblem {
    /// A non-boolean `append` value (the raw value text).
    InvalidValue(String),
    /// An attribute other than `append` (strict callers
    /// reject it; lenient callers never see it).
    UnexpectedAttr(String),
    /// quick-xml attribute decoding failed (raw message).
    Malformed(String),
}

/// Validate the `append` attribute of one option element start tag.
///
/// `strict` rejects any other attribute (the formatter
/// config); lenient mode ignores them (the linter config).
/// Returns the parsed boolean (`true`/`false`,
/// case-insensitive), or `None` when absent.
pub fn check_append(e: &BytesStart<'_>, strict: bool) -> Result<Option<bool>, AppendProblem> {
    let mut append = None;
    for attr in e.attributes() {
        let attr = attr.map_err(|ex| AppendProblem::Malformed(ex.to_string()))?;
        let key: &str = attr.key.as_ref();
        if key != "append" {
            if strict {
                return Err(AppendProblem::UnexpectedAttr(key.to_string()));
            }
            continue;
        }
        let value: &str = &attr.value;
        if value.eq_ignore_ascii_case("true") {
            append = Some(true);
        } else if value.eq_ignore_ascii_case("false") {
            append = Some(false);
        } else {
            return Err(AppendProblem::InvalidValue(value.to_string()));
        }
    }
    Ok(append)
}

/// 1-based line number of byte `pos` in `text`.
#[must_use]
pub fn line_at(text: &str, pos: usize) -> u32 {
    let upto = text.get(..pos.min(text.len())).unwrap_or("");
    u32::try_from(upto.matches('\n').count()).unwrap_or(u32::MAX) + 1
}

/// Per-document element handler for [`run_config_xml`]:
/// the schema's state machine lives here, the event loop
/// in the shared runner.
pub trait ConfigXmlHandler<E> {
    /// One trimmed-by-caller text or CDATA chunk.
    fn on_text(&mut self, chunk: &str, line: u32) -> Result<(), E>;
    /// A start (`empty = false`) or empty-element tag.
    fn on_start(&mut self, e: &BytesStart<'_>, name: &str, line: u32, empty: bool)
    -> Result<(), E>;
    /// An end tag.
    fn on_end(&mut self, name: &str, line: u32) -> Result<(), E>;
}

/// Drive the quick-xml event loop shared by both config
/// parsers: no text trimming, end-name checking, and the
/// identical malformed-XML / unresolved-entity errors.
/// `err` builds the caller's error value from a line and
/// message. Returns when the document ends; the caller
/// validates its final state (premature-EOF wording is
/// schema-specific).
pub fn run_config_xml<E>(
    text: &str,
    handler: &mut dyn ConfigXmlHandler<E>,
    err: impl Fn(u32, String) -> E,
) -> Result<(), E> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    reader.config_mut().check_end_names = true;
    loop {
        let pos = usize::try_from(reader.buffer_position())
            .unwrap_or(0)
            .min(text.len());
        let line = line_at(text, pos);
        match reader.read_event() {
            Err(e) => return Err(err(line, format!("malformed config XML: {e}"))),
            Ok(Event::Eof) => break,
            Ok(Event::Decl(_) | Event::PI(_) | Event::Comment(_) | Event::DocType(_)) => {}
            Ok(Event::Text(e)) => {
                handler.on_text(&e.xml_content(XmlVersion::Implicit1_0), line)?;
            }
            Ok(Event::CData(e)) => handler.on_text(e.as_ref(), line)?,
            Ok(Event::Start(e)) => {
                let name = e.name().as_ref().to_string();
                handler.on_start(&e, &name, line, false)?;
            }
            Ok(Event::Empty(e)) => {
                let name = e.name().as_ref().to_string();
                handler.on_start(&e, &name, line, true)?;
            }
            Ok(Event::GeneralRef(e)) => {
                return Err(err(
                    line,
                    format!(
                        "malformed config XML: unresolved entity reference '&{};'",
                        e.as_ref()
                    ),
                ));
            }
            Ok(Event::End(e)) => handler.on_end(e.name().as_ref(), line)?,
        }
    }
    Ok(())
}
