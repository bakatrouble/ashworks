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
pub mod gaps;
pub mod lit_span;
mod logos_token;
pub mod regex;
pub mod scanner;
pub mod string;
pub mod token;
pub mod token_names;
pub mod xml;
pub(crate) mod xml_content;
pub mod xml_scan;

pub use gaps::{Gap, Segment};
pub use scanner::{tokenize, tokenize_all, tokenize_all_with_trivia, tokenize_with_trivia};
pub use token::{LexError, LitSpan, Span, Token, TokenKind};
pub use xml::{
    XmlCode, XmlMark, XmlProbe, XmlScanError, decode_xml_text, scan_xml, scan_xml_with_holes,
};
