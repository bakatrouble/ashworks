//! Logos-based tokenizer mirroring `Scanner.java` + `Tokens.java`.
//!
//! Covers the smallest compilable ActionScript subset: identifiers, keywords,
//! numeric/string literals, regex literals (with regex-vs-division lookback
//! mirroring `Scanner.slash_state`), E4X XML literals (one `Xml` token scanned
//! where a primary is expected, mirroring `parseXMLLiteral` + the `xmltext`
//! scanner states), punctuation/operators, `//` + `/* */` comments (skipped),
//! and line-terminator tracking for ASI-adjacent decisions.

pub mod cursor;
pub(crate) mod cursor_xml;
pub mod lit_span;
/// Numeric literals are recognized by the Logos token definitions.
pub mod number {}
/// Operators are recognized by the Logos token definitions.
pub mod punct {}
mod logos_token;
pub mod regex;
pub mod scanner;
pub mod string;
pub mod token;
pub mod token_names;
pub mod xml;
pub mod xml_scan;

pub use scanner::{tokenize, tokenize_all};
pub use token::{LexError, LitSpan, Span, Symbol, Token, TokenKind};
pub use xml::{XmlMark, XmlProbe, XmlScanError, XmlSeg, decode_xml_text, scan_xml};
