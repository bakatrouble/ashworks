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

pub(crate) use productions::parse_application_component;

use std::collections::HashSet;
use std::fmt;

use crate::dom::{Attribute, Document, Tag};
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    Xml(String),
    UnexpectedEnd,
    MismatchedEnd {
        expected: String,
        found: String,
        /// Xerces locator line of the offending end tag.
        line: u32,
        /// Xerces locator column (end-tag name start, just past `</`).
        col: u32,
    },
    UnexpectedText {
        context: &'static str,
    },
    UnexpectedElement {
        qualified: String,
        /// Qualified name of the enclosing production/tag, for the
        /// reference `is not allowed to follow` message.
        parent: String,
    },
    UnsupportedLanguage {
        element: String,
        production: &'static str,
    },
    RootMustBeComponent {
        found: String,
    },
    TrailingContent,
    /// `<fx:Vector>` without its required `type` attribute
    /// (`mxml.InterfaceCompiler.VectorTypeRequired`).
    VectorTypeRequired {
        line: u32,
    },
    /// `<s:State>` without its required `name` attribute
    /// (`mxml.InterfaceCompiler.StateNameRequired`).
    StateNameRequired {
        line: u32,
    },
    /// `<fx:XML>` with inline content must have exactly one root tag
    /// (`mxml.builder.XMLBuilder.OnlyOneRootTag`).
    XmlSingleRoot,
    /// `<?xml …?>` PI not at offset 0
    /// (`mxml.InterfaceCompiler.WhitespaceBeforePI`).
    WhitespaceBeforePi {
        line: u32,
        col: u32,
    },
    /// Two different language namespaces in one document
    /// (`mxml.dom.MxmlScanner.ConflictingLanguageVersion`).
    ConflictingLanguageNamespace {
        line: u32,
        col: u32,
        ns1: String,
        ns2: String,
    },
    /// Second element child of an inline component: the grammar allows
    /// exactly one (`Parse error: '<x>' is not allowed to follow '</y>'.`).
    InlineSecondRoot {
        line: u32,
        col: u32,
        qualified: String,
        first: String,
    },
    /// Bad `className` on `<fx:Component>`
    /// (`mxml.InterfaceCompiler.ClassNameInvalidActionScriptIdentifier`).
    ClassNameInvalid {
        line: u32,
    },
    /// Repeated `className` on `<fx:Component>`
    /// (`mxml.InterfaceCompiler.ClassNameSpecifiedMoreThanOnce`).
    ClassNameSpecifiedMoreThanOnce {
        line: u32,
    },
    /// `<fx:Definition>` without a `name` attribute
    /// (`mxml.analyzer.SyntaxAnalyzer.DefinitionMustHaveNameError`).
    DefinitionNameRequired {
        line: u32,
    },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Xml(e) => write!(f, "XML error: {e}"),
            ParseError::UnexpectedEnd => write!(f, "unexpected end of input"),
            ParseError::MismatchedEnd { expected, .. } => write!(
                f,
                "The element type '{expected}' must be terminated by the matching end-tag '</{expected}>'."
            ),
            ParseError::UnexpectedText { context } => {
                write!(f, "unexpected text in {context}")
            }
            ParseError::UnexpectedElement { qualified, parent } => {
                write!(
                    f,
                    "Parse error: '{qualified}' is not allowed to follow '{parent}'."
                )
            }
            ParseError::UnsupportedLanguage {
                element,
                production,
            } => write!(
                f,
                "unsupported language element <{element}> ({production} not in spike subset)"
            ),
            ParseError::RootMustBeComponent { found } => {
                write!(f, "document root must be a component, found <{found}>")
            }
            ParseError::TrailingContent => {
                write!(
                    f,
                    "The markup in the document following the root element must be well-formed."
                )
            }
            ParseError::VectorTypeRequired { .. } => {
                write!(f, "'type' is a required attribute for the Vector tag.")
            }
            ParseError::StateNameRequired { .. } => {
                write!(f, "'name' is a required attribute for the State tag.")
            }
            ParseError::XmlSingleRoot => {
                write!(f, "Only one root tag is allowed.")
            }
            ParseError::WhitespaceBeforePi { .. } => write!(
                f,
                "Whitespace is not allowed before an XML Processing Instruction (<? ... ?>)."
            ),
            ParseError::ConflictingLanguageNamespace { ns1, ns2, .. } => write!(
                f,
                "Only one language namespace must be specified per document. Found '{ns1}' and '{ns2}'."
            ),
            ParseError::InlineSecondRoot {
                qualified, first, ..
            } => write!(
                f,
                "Parse error: '<{qualified}>' is not allowed to follow '</{first}>'.",
            ),
            ParseError::ClassNameInvalid { .. } => {
                write!(f, "class name must be a valid ActionScript identifier.")
            }
            ParseError::ClassNameSpecifiedMoreThanOnce { .. } => {
                write!(f, "class name specified more than once in document.")
            }
            ParseError::DefinitionNameRequired { .. } => {
                write!(f, "A Definition must have a name attribute.")
            }
        }
    }
}

impl std::error::Error for ParseError {}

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
    let (toks, language_namespace) = tokenize(source)?;
    if matches!(toks.first(), Some(Tok::Text(_))) {
        return Err(ParseError::Xml(
            "content is not allowed in prolog".to_string(),
        ));
    }
    let mut cursor = Cursor {
        toks,
        pos: 0,
        recover: false,
        errors: Vec::new(),
        inner_class_names: HashSet::new(),
    };
    let Some(open) = cursor.next_open() else {
        return Err(ParseError::UnexpectedEnd);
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
    })
}

/// Entry point collecting *every* element-level diagnostic instead of
/// bailing on the first (mirrors the reference, which reports all
/// sibling errors in one run). A failing child element is recorded and
/// its subtree skipped; structural failures (truncation, bad root,
/// trailing content) still abort the run but join the collected errors.
/// Returns `Ok` only when no error was recorded.
pub fn parse_all(source: &str) -> Result<Document, Vec<ParseError>> {
    let (toks, language_namespace) = match tokenize(source) {
        Ok(pair) => pair,
        Err(error) => return Err(vec![error]),
    };
    if matches!(toks.first(), Some(Tok::Text(_))) {
        return Err(vec![ParseError::Xml(
            "content is not allowed in prolog".to_string(),
        )]);
    }
    let mut cursor = Cursor {
        toks,
        pos: 0,
        recover: true,
        errors: Vec::new(),
        inner_class_names: HashSet::new(),
    };
    let Some(open) = cursor.next_open() else {
        return Err(vec![ParseError::UnexpectedEnd]);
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
