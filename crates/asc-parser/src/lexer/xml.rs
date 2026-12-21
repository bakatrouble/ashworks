//! E4X XML scanning facade: the generic scanner lives in
//! `ash-xml` ([`ash_xml`]); this module re-exports the E4X-mode
//! entry points and types the lexer/parser already use.

pub use ash_xml::{
    XmlCode, XmlMark, XmlProbe, XmlScanError, XmlScanOptions, decode_xml_text, scan_xml,
    scan_xml_with_holes,
};
