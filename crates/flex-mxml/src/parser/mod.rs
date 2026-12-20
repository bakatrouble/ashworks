//! `Grammar.jj` subset parser.
//!
//! Architecture mirrors the Java side: the `scan` module is `MxmlScanner`
//! (SAX events classified by `findElementType` into language tags vs
//! generic components), and the `productions` module holds the
//! `Grammar.jj` productions of the same name. Tokens are fused straight
//! into [`crate::dom`] nodes — the Java `MxmlVisitor` / `SyntaxTreeBuilder`
//! split comes back with the builder layer, which is out of
//! scope for this subset parser.

mod checks;
mod cursor;
mod diag;
mod lexstate;
mod productions;
mod refs;
mod scan;
mod scan_fault;
mod tagcheck;
mod tokenize;
mod tokenize_misc;

pub use checks::xml_problem;

pub(crate) use productions::{parse_anonymous_object, parse_application_component};

use std::collections::HashSet;

use crate::dom::{Attribute, Document, Node, Tag};
use scan::Lang;
use tokenize::tokenize;

/// One scanner token: an element boundary or character data (the Java
/// `CDATA` token covers both `Text` and `CData` events).
#[derive(Debug, Clone)]
pub(crate) enum Tok {
    Open {
        tag: Tag,
        lang: Option<Lang>,
        attrs: Vec<Attribute>,
    },
    Close {
        qualified: String,
        /// JavaCC end-token kind for language elements with a specific
        /// `END_*` token (`Grammar.jj` productions terminate on
        /// `<END_SCRIPT>`, `<END_PRIVATE>`, …); `None` is the generic
        /// `<END_ELEMENT>` kind. Lex-state downgrades apply, and the
        /// kind is only known when the end tag is XML-well-formed
        /// (Xerces fatals before the scanner emits a token otherwise).
        lang: Option<Lang>,
        /// Whether the end tag matched the innermost open element name
        /// (as written) in the XML nesting stack — the SAX
        /// well-formedness condition for the token to reach the
        /// grammar at all (`MxmlScanner.java` runs over a validating-
        /// off but well-formedness-checking SAX source).
        well_formed: bool,
        /// When not well-formed, the innermost open element name (the
        /// Xerces `MismatchedEnd` expected side).
        xml_expected: Option<String>,
        /// 1-based source line of the `<`.
        line: u32,
        /// 1-based source column of the `<`.
        col: u32,
    },
    /// Character data: decoded text plus the 1-based (line, column) of
    /// its first source character (the Java CDATA token's begin position).
    Text(String, u32, u32),
}

/// Parse failure. Byte offsets are not tracked (tokens are pre-collected);
/// location info is limited to the offending element name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("XML error: {0}")]
    Xml(String),
    /// Xerces fatal error `ContentIllegalInProlog`
    /// (`XMLDocumentScannerMMImpl.java:879`), surfaced by the Flex scanner as
    /// `ScannerError` (`MxmlScanner.java:852-859`). Carried as a variant so
    /// recovery picks the positioned `1:1` block without reading the text.
    #[error("XML error: content is not allowed in prolog")]
    PrologContent,
    #[error("unexpected end of input")]
    UnexpectedEnd,
    /// No root element before EOF (`'' is not allowed to follow ''` at
    /// the EOF position; reference Grammar.jj InvalidToken shape).
    #[error("Parse error: '' is not allowed to follow ''.")]
    EmptyDocument {
        /// 1-based EOF line.
        line: u32,
        /// 1-based EOF column.
        col: u32,
    },
    /// Input of at most three bytes with no root element: the reference
    /// scanner reports premature EOF at `1:1` instead (probed boundary).
    #[error("Premature end of file.")]
    PrematureEndOfFile,
    #[error(
        "The element type '{expected}' must be terminated by the matching end-tag '</{expected}>'."
    )]
    MismatchedEnd {
        expected: String,
        found: String,
        /// Xerces locator line of the offending end tag.
        line: u32,
        /// Xerces locator column (end-tag name start, just past `</`).
        col: u32,
    },
    /// JavaCC `ParseException` remapped by `InterfaceCompiler.parseMXML`
    /// (`InterfaceCompiler.java:556-582`) to `InvalidToken`
    /// (`compiler_en.properties:449`): `child`/`parent` are the following
    /// and previous token images (`<Tag>`, `</Tag>`, character data, or
    /// `''` at stream start), positioned at the following token.
    #[error("Parse error: '{child}' is not allowed to follow '{parent}'.")]
    InvalidToken {
        parent: String,
        child: String,
        line: u32,
        col: u32,
    },
    /// Xerces scanner fatal (`ScannerError` in `MxmlScanner.java:598-644`
    /// of `InterfaceCompiler`): the localized message plus the SAX
    /// locator position. `colon` selects the `CompilerMessage` log shape
    /// (`col: N:`) over the `logError(path, line, col, msg)` shape.
    #[error("{message}")]
    ScannerError {
        message: String,
        line: u32,
        col: u32,
        colon: bool,
    },
    /// Child element inside a leaf-text element (Style/Script/…): the
    /// reference grammar names the preceding character data as the
    /// token the child may not follow (`flex2/compiler/mxml/InterfaceCompiler.java:2358`,
    /// `InvalidToken`).
    #[error("Parse error: '<{qualified}>' is not allowed to follow '{parent}'.")]
    UnexpectedElementAt {
        qualified: String,
        /// Character data accumulated before the child element.
        parent: String,
        /// 1-based line of the child element.
        line: u32,
        /// 1-based column of the child element.
        col: u32,
    },
    /// Trailing element markup (`MarkupNotRecognizedInMisc` remapped to
    /// `InvalidMarkupAfterRootElement`, `InterfaceCompiler.java:617-623`).
    #[error("The markup in the document following the root element must be well-formed.")]
    TrailingContent {
        /// 1-based line of the trailing element's name.
        line: u32,
        /// 1-based column just past its `<`.
        col: u32,
    },
    /// Trailing character data (`ContentIllegalInTrailingMisc`).
    #[error("Content is not allowed in trailing section.")]
    TrailingText {
        /// 1-based line of the trailing character data.
        line: u32,
        /// 1-based column of its first character.
        col: u32,
    },
    /// `<fx:Binding>` under `<fx:Declarations>`: admitted by
    /// `parseDeclarations`/`parseFacelessComponent` (`Grammar.jj:311-332`,
    /// `389-407`), rejected by the builder
    /// (`DocumentBuilder.java:767`, `LanguageNodeInDeclarationError`).
    #[error("'{image}' must be a child of the root tag.")]
    BindingInDeclarations {
        /// Token image of the binding element (`<fx:Binding>`).
        image: String,
        line: u32,
    },
    /// `<fx:Vector>` without its required `type` attribute
    /// (`mxml.InterfaceCompiler.VectorTypeRequired`).
    #[error("'type' is a required attribute for the Vector tag.")]
    VectorTypeRequired { line: u32 },
    /// `<s:State>` without its required `name` attribute
    /// (`mxml.InterfaceCompiler.StateNameRequired`).
    #[error("'name' is a required attribute for the State tag.")]
    StateNameRequired { line: u32 },
    /// `<fx:XML>` with inline content must have exactly one root tag
    /// (`mxml.builder.XMLBuilder.OnlyOneRootTag`).
    #[error("Only one root tag is allowed.")]
    XmlSingleRoot,
    /// `<?xml …?>` PI not at offset 0
    /// (`mxml.InterfaceCompiler.WhitespaceBeforePI`).
    #[error("Whitespace is not allowed before an XML Processing Instruction (<? ... ?>).")]
    WhitespaceBeforePi { line: u32, col: u32 },
    /// Two different language namespaces in one document
    /// (`mxml.dom.MxmlScanner.ConflictingLanguageVersion`).
    #[error(
        "Only one language namespace must be specified per document. Found '{ns1}' and '{ns2}'."
    )]
    ConflictingLanguageNamespace {
        line: u32,
        col: u32,
        ns1: String,
        ns2: String,
    },
    /// Second element child of an inline component: the grammar allows
    /// exactly one (`Parse error: '<x>' is not allowed to follow '</y>'.`).
    #[error("Parse error: '<{qualified}>' is not allowed to follow '</{first}>'.")]
    InlineSecondRoot {
        line: u32,
        col: u32,
        qualified: String,
        first: String,
    },
    /// Bad `className` on `<fx:Component>`
    /// (`mxml.InterfaceCompiler.ClassNameInvalidActionScriptIdentifier`).
    #[error("class name must be a valid ActionScript identifier.")]
    ClassNameInvalid { line: u32 },
    /// Repeated `className` on `<fx:Component>`
    /// (`mxml.InterfaceCompiler.ClassNameSpecifiedMoreThanOnce`).
    #[error("class name specified more than once in document.")]
    ClassNameSpecifiedMoreThanOnce { line: u32 },
    /// `<fx:Definition>` without a `name` attribute
    /// (`mxml.analyzer.SyntaxAnalyzer.DefinitionMustHaveNameError`).
    #[error("A Definition must have a name attribute.")]
    DefinitionNameRequired { line: u32 },
}

pub(crate) struct Cursor {
    pub(crate) toks: Vec<Tok>,
    pub(crate) pos: usize,
    /// When set, child-element failures are recorded and skipped instead
    /// of aborting (`parse_all`). `parse` leaves this off: identical
    /// behavior to before, first error aborts.
    pub(crate) recover: bool,
    /// Diagnostics collected by recovery loops.
    pub(crate) errors: Vec<ParseError>,
    /// User `className`s registered by inline components so far
    /// (`InterfaceCompiler.innerClassNames`).
    pub(crate) inner_class_names: HashSet<String>,
}

pub(crate) struct Open {
    pub(crate) tag: Tag,
    pub(crate) lang: Option<Lang>,
    pub(crate) attrs: Vec<Attribute>,
}

/// Entry point: `parseApplication` — one root component + EOF.
///
/// Leading character data is rejected as a prolog violation, mirroring
/// the reference (`Content is not allowed in prolog`).
pub fn parse(source: &str) -> Result<Document, ParseError> {
    let (toks, language_namespace, pi_warnings, prefix_ns) = tokenize(source)?;
    if matches!(toks.first(), Some(Tok::Text(..))) {
        return Err(ParseError::PrologContent);
    }
    let mut cursor = Cursor {
        toks,
        pos: 0,
        recover: false,
        errors: Vec::new(),
        inner_class_names: HashSet::new(),
    };
    let Some(open) = cursor.next_open() else {
        return Err(diag::empty_document_error(source));
    };
    if open.lang.is_some() {
        return Err(diag::root_language_error(&open, source));
    }
    let root = parse_application_component(&mut cursor, open)
        .map_err(|error| diag::map_unexpected_end(error, source))?;
    if let Some(error) = diag::trailing_error(&cursor) {
        return Err(error);
    }
    Ok(Document {
        root,
        language_namespace,
        pi_warnings,
        prefix_ns,
    })
}

/// Entry point collecting *every* element-level diagnostic instead of
/// bailing on the first (mirrors the reference, which reports all
/// sibling errors in one run). A failing child element is recorded and
/// its subtree skipped; structural failures (truncation, bad root,
/// trailing content) still abort the run but join the collected errors.
/// Returns `Ok` only when no error was recorded.
pub fn parse_all(source: &str) -> Result<Document, Vec<ParseError>> {
    let (toks, language_namespace, pi_warnings, prefix_ns) = match tokenize(source) {
        Ok(tuple) => tuple,
        Err(error) => return Err(vec![error]),
    };
    if matches!(toks.first(), Some(Tok::Text(..))) {
        return Err(vec![ParseError::PrologContent]);
    }
    let mut cursor = Cursor {
        toks,
        pos: 0,
        recover: true,
        errors: Vec::new(),
        inner_class_names: HashSet::new(),
    };
    let Some(open) = cursor.next_open() else {
        return Err(vec![diag::empty_document_error(source)]);
    };
    if open.lang.is_some() {
        return Err(vec![diag::root_language_error(&open, source)]);
    }
    match parse_application_component(&mut cursor, open) {
        Ok(root) => {
            if let Some(error) = diag::trailing_error(&cursor) {
                cursor.errors.push(error);
            }
            if cursor.errors.is_empty() {
                Ok(Document {
                    root,
                    language_namespace,
                    pi_warnings,
                    prefix_ns,
                })
            } else {
                Err(cursor.errors)
            }
        }
        Err(fatal) => {
            cursor.errors.push(fatal);
            Err(cursor
                .errors
                .into_iter()
                .map(|error| diag::map_unexpected_end(error, source))
                .collect())
        }
    }
}

/// External-XML entry point (`SyntaxAnalyzer.parseExternalXML`,
/// `parseAnonymousObject`): parse one anonymous-object root element
/// from a standalone XML file (the `fx:Model`/`fx:XML` `source=`
/// payload). The root keeps its tag, attributes, and children.
pub fn parse_xml_fragment(source: &str) -> Result<Node, ParseError> {
    let (toks, _, _, _) = tokenize(source)?;
    if matches!(toks.first(), Some(Tok::Text(..))) {
        return Err(ParseError::PrologContent);
    }
    let mut cursor = Cursor {
        toks,
        pos: 0,
        recover: false,
        errors: Vec::new(),
        inner_class_names: HashSet::new(),
    };
    let Some(open) = cursor.next_open() else {
        return Err(diag::empty_document_error(source));
    };
    parse_anonymous_object(&mut cursor, open, String::new())
        .map_err(|error| diag::map_unexpected_end(error, source))
}
