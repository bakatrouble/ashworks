//! `ash-xml`: the generic XML scanner over the shared tree in
//! [`ash_ast::xml`], extracted from the AS3 lexer's E4X scanner.
//!
//! Two entry shapes share one scanner:
//!
//! - [`scan_xml`] probes for one E4X-style literal at a `<`,
//!   leaving `{…}` embedded sources as holes through a callback
//!   (the AS3 lexer/parser layer); [`XmlScanOptions::E4X`] keeps
//!   that mode's behavior (entity + `\uXXXX` decoding, holes on,
//!   `<!…>` declarations rejected).
//! - [`parse_document`] / [`parse_fragment`] parse standalone
//!   XML (prolog/epilog markup, declarations, plain text) with
//!   entity-only decoding and no holes:
//!   [`XmlScanOptions::STANDALONE`].
//!
//! Positions are byte ranges with 1-based line/column on every
//! node; text and attribute values come back entity-decoded.

mod content;
mod decode;
mod document;
mod scan;
mod tag;

pub use document::{parse_document, parse_fragment};
pub use scan::{
    XmlCode, XmlMark, XmlProbe, XmlScanError, XmlScanOptions, decode_xml_entities, decode_xml_text,
    scan_xml, scan_xml_with_holes, scan_xml_with_options,
};
