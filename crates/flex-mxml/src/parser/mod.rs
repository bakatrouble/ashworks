//! `Grammar.jj` subset parser.
//!
//! Architecture mirrors the Java side: the `scan` module is `MxmlScanner`
//! (SAX events classified by `findElementType` into language tags vs
//! generic components), and the `productions` module holds the
//! `Grammar.jj` productions of the same name. Tokens are fused straight
//! into [`crate::dom`] nodes — the Java `MxmlVisitor` / `SyntaxTreeBuilder`
//! split comes back with the builder layer, which is out of spike scope.

mod checks;
mod cursor;
mod productions;
mod scan;

pub use checks::xml_problem;

pub(crate) use productions::{parse_anonymous_object, parse_application_component};

use std::collections::HashSet;

use crate::dom::{Attribute, Document, Node, Tag};
use scan::{Lang, tokenize};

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
        /// 1-based source line of the `<`.
        line: u32,
        /// 1-based source column of the `<`.
        col: u32,
    },
    Text(String),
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
    #[error("unexpected text in {context}")]
    UnexpectedText { context: &'static str },
    #[error("Parse error: '{qualified}' is not allowed to follow '{parent}'.")]
    UnexpectedElement {
        qualified: String,
        /// Qualified name of the enclosing production/tag, for the
        /// reference `is not allowed to follow` message.
        parent: String,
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
    #[error("unsupported language element <{element}> ({production} not in spike subset)")]
    UnsupportedLanguage {
        element: String,
        production: &'static str,
    },
    #[error("document root must be a component, found <{found}>")]
    RootMustBeComponent { found: String },
    #[error("The markup in the document following the root element must be well-formed.")]
    TrailingContent,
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

/// Diagnostic for a document with no root element token: inputs of at
/// most three bytes report premature EOF at `1:1`; longer inputs
/// (prolog-only decl, whitespace padding) report the empty-token
/// InvalidToken at the EOF position (reference-probed boundary).
fn empty_document_error(source: &str) -> ParseError {
    if source.len() <= 3 {
        return ParseError::PrematureEndOfFile;
    }
    let line = u32::try_from(source.matches('\n').count()).unwrap_or(u32::MAX) + 1;
    let last_line_len = source.rsplit('\n').next().map_or(0, str::len);
    let col = u32::try_from(last_line_len).unwrap_or(u32::MAX) + 1;
    ParseError::EmptyDocument { line, col }
}

/// Entry point: `parseApplication` — one root component + EOF.
///
/// Leading character data is rejected as a prolog violation, mirroring
/// the reference (`Content is not allowed in prolog`).
pub fn parse(source: &str) -> Result<Document, ParseError> {
    let (toks, language_namespace, pi_warnings) = tokenize(source)?;
    if matches!(toks.first(), Some(Tok::Text(_))) {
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
        return Err(empty_document_error(source));
    };
    if open.lang.is_some() {
        return Err(ParseError::RootMustBeComponent {
            found: open.tag.qualified(),
        });
    }
    let root = parse_application_component(&mut cursor, open)?;
    if cursor.peek().is_some() {
        return Err(ParseError::TrailingContent);
    }
    Ok(Document {
        root,
        language_namespace,
        pi_warnings,
    })
}

/// Entry point collecting *every* element-level diagnostic instead of
/// bailing on the first (mirrors the reference, which reports all
/// sibling errors in one run). A failing child element is recorded and
/// its subtree skipped; structural failures (truncation, bad root,
/// trailing content) still abort the run but join the collected errors.
/// Returns `Ok` only when no error was recorded.
pub fn parse_all(source: &str) -> Result<Document, Vec<ParseError>> {
    let (toks, language_namespace, pi_warnings) = match tokenize(source) {
        Ok(triple) => triple,
        Err(error) => return Err(vec![error]),
    };
    if matches!(toks.first(), Some(Tok::Text(_))) {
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
        return Err(vec![empty_document_error(source)]);
    };
    if open.lang.is_some() {
        return Err(vec![ParseError::RootMustBeComponent {
            found: open.tag.qualified(),
        }]);
    }
    match parse_application_component(&mut cursor, open) {
        Ok(root) => {
            if cursor.peek().is_some() {
                cursor.errors.push(ParseError::TrailingContent);
            }
            if cursor.errors.is_empty() {
                Ok(Document {
                    root,
                    language_namespace,
                    pi_warnings,
                })
            } else {
                Err(cursor.errors)
            }
        }
        Err(fatal) => {
            cursor.errors.push(fatal);
            Err(cursor.errors)
        }
    }
}

/// External-XML entry point (`SyntaxAnalyzer.parseExternalXML`,
/// `parseAnonymousObject`): parse one anonymous-object root element
/// from a standalone XML file (the `fx:Model`/`fx:XML` `source=`
/// payload). The root keeps its tag, attributes, and children.
pub fn parse_xml_fragment(source: &str) -> Result<Node, ParseError> {
    let (toks, _, _) = tokenize(source)?;
    if matches!(toks.first(), Some(Tok::Text(_))) {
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
        return Err(empty_document_error(source));
    };
    parse_anonymous_object(&mut cursor, open)
}
