//! Data model for the Flex CSS subset spike.
//!
//! Mirrors the Java side (`flash.css.StyleSheet` / `Rule` / `StyleRule` /
//! `MediaRule` / `FontFaceRule` / `StyleDeclaration`, plus
//! `flex2.compiler.css.StyleModule` grouping) without any dependency on the
//! CSS parser or selector crates: [`StyleSheet`] is plain owned data.

use crate::selector::SelectorAst;

/// A whole parsed style sheet: `@namespace` declarations plus top-level rules.
///
/// Java: `flash.css.StyleSheet` (list of `Rule`) as consumed by
/// `StyleModule.extractStyles`.
#[derive(Clone, Debug, Default)]
pub struct StyleSheet {
    /// `@namespace` declarations in source order (prefix `None` = default).
    pub namespaces: Vec<NamespaceDecl>,
    /// Top-level rules in source order (style, media, font-face, ...).
    pub rules: Vec<Rule>,
    /// Non-fatal problems (unsupported selectors/values, skipped rules).
    /// Mirrors the SAC `ErrorHandler.warning` / `SelectorTypeNotSupported` /
    /// `ConditionTypeNotSupported` log path.
    pub warnings: Vec<ParseWarning>,
}

/// `@namespace [prefix] "uri";` — maps a selector prefix to a namespace URI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamespaceDecl {
    pub prefix: Option<String>,
    pub uri: String,
    pub line: u32,
}

/// One top-level rule. Java: `flash.css.Rule` subclasses.
#[derive(Clone, Debug)]
pub enum Rule {
    Style(StyleRule),
    Media(MediaRule),
    FontFace(FontFaceRule),
    /// `@import "x";` — recorded, never fetched (spike scope).
    Import(String),
    /// `@charset` is consumed by the tokenizer per CSS spec; anything else
    /// unknown is kept here so callers can see what was skipped.
    IgnoredAtRule {
        name: String,
        prelude: String,
    },
}

/// `selector-list { declarations }`. Java: `flash.css.StyleRule`.
#[derive(Clone, Debug)]
pub struct StyleRule {
    /// One entry per comma-separated selector, source order.
    pub selectors: Vec<StyledSelector>,
    pub declarations: Vec<Declaration>,
    pub line: u32,
}

/// A single selector with both its raw text and its parsed AST.
/// The AST converts on demand to a servo `selectors` selector for matching.
#[derive(Clone, Debug)]
pub struct StyledSelector {
    pub raw: String,
    pub ast: SelectorAst,
    /// Compiled form, filled once `@namespace` prefixes are all known
    /// (second pass in [`crate::parse_stylesheet`]). `None` when the
    /// selector was rejected as unsupported. The name is legacy
    /// (`parcel_selectors` era): `flex-compiler-core`
    /// constructs `StyledSelector` literals with it, so the rename to
    /// match the `selectors` type waits until that crate is next
    /// touched.
    pub parcel: Option<selectors::parser::Selector<crate::selector::FlexSelector>>,
}

/// `@media query-list { rules }`. Java: `flash.css.MediaRule`.
#[derive(Clone, Debug)]
pub struct MediaRule {
    /// Raw media queries, one per `and`-separated part
    /// (Java: `MediaList.getQueries()`).
    pub queries: Vec<String>,
    pub rules: Vec<StyleRule>,
    pub line: u32,
}

/// `@font-face { ... }`. Java: `flash.css.FontFaceRule`.
/// Descriptors are kept; no font is loaded (`FontManager` out of scope).
#[derive(Clone, Debug, Default)]
pub struct FontFaceRule {
    pub family: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub sources: Vec<FontSource>,
    /// All other descriptors (unicode-range, embedAsCFF, ...) as raw values.
    pub extra: Vec<Declaration>,
    pub line: u32,
    /// Java `_line` embed-param value: the line after the rule's
    /// opening brace (1-based brace line + 1), captured by the
    /// driver at block entry. `0` when built programmatically
    /// (hash falls back to [`FontFaceRule::line`]).
    pub hash_line: u32,
}

/// One `src:` entry. Java: `LocalSource` / `URLSource`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontSource {
    Local(String),
    Url(String),
}

/// One `name: value[!important]` declaration.
/// Java: `flash.css.StyleDeclaration` descriptor entry → `StyleProperty`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declaration {
    pub name: String,
    pub value: CssValue,
    pub important: bool,
    pub line: u32,
}

/// A declaration value normalized the way `Descriptor.getValueAsString`
/// normalizes it for ActionScript codegen (`StyleProperty` value strings).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CssValue {
    /// Quoted string, stored *with* quotes: `"Verdana"`.
    Quoted(String),
    /// Bare keyword/identifier that is neither a color, a length keyword,
    /// nor a boolean: `"bold"` (Java quotes these too).
    IdentQuoted(String),
    /// `true` / `false` stay bare.
    Bool(bool),
    /// Plain number: `42`, `250`.
    Number(String),
    /// Length already converted to px integer string: `11px` → `11`.
    Length(String),
    /// Color as `0xRRGGBB` (also `haloGreen`-style named colors).
    Color(String),
    /// `url(x)` / unquoted-url → quoted string.
    Url(String),
    /// `Embed(...)`, `ClassReference(...)`, `PropertyReference(...)`,
    /// `local(...)`: `Name(arg, arg)`.
    Function { name: String, args: Vec<String> },
    /// Comma-separated list, rendered `[a, b]`.
    List(Vec<CssValue>),
}

impl CssValue {
    /// The ActionScript-facing string, mirroring `StyleProperty.toString`
    /// (`name:value;`) value half.
    #[must_use]
    pub fn to_flex_string(&self) -> String {
        match self {
            CssValue::Quoted(s)
            | CssValue::IdentQuoted(s)
            | CssValue::Number(s)
            | CssValue::Length(s)
            | CssValue::Color(s)
            | CssValue::Url(s) => s.clone(),
            CssValue::Bool(b) => b.to_string(),
            CssValue::Function { name, args } => format!("{}({})", name, args.join(", ")),
            CssValue::List(items) => {
                let inner: Vec<String> = items.iter().map(CssValue::to_flex_string).collect();
                format!("[{}]", inner.join(", "))
            }
        }
    }
}

/// Non-fatal parse problem with a 1-based line number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseWarning {
    pub line: u32,
    pub message: String,
}

impl ParseWarning {
    pub fn new(line: u32, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

/// Fatal parse failure for one declaration value or selector.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FlexError {
    /// `Descriptor.ValueNotSupported` / `InvalidFormat`.
    #[error("value not supported: {0}")]
    ValueNotSupported(String),
    /// `Descriptor.FunctionNotSupported`.
    #[error("function not supported: {0}")]
    FunctionNotSupported(String),
    /// `SelectorTypeNotSupported` / `ConditionTypeNotSupported`.
    #[error("selector not supported: {0}")]
    SelectorNotSupported(String),
}
