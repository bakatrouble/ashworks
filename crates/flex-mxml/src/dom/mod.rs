//! Typed MXML DOM subset, mirroring `flex2.compiler.mxml.dom.*Node`.
//!
//! Only the node kinds in the supported subset exist so far; every
//! other `Grammar.jj` language tag fails loudly in the parser with
//! [`crate::parser::ParseError::UnsupportedLanguage`] instead of being
//! silently folded into a generic component.

/// One `name="value"` pair. `xmlns` / `xmlns:*` declarations are consumed
/// during namespace resolution and never appear here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub name: String,
    pub value: String,
}

/// An element name plus its resolved namespace URI ("" when unprefixed and
/// no default namespace is in scope).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub prefix: String,
    pub local: String,
    pub namespace: String,
    /// 1-based source line of the element's `<` (`0` for synthesized tags
    /// built during lowering, which never surface diagnostics).
    pub line: u32,
    /// 1-based source column of the element's `<` (`0` for synthesized
    /// tags, same rule as `line`).
    pub col: u32,
    /// 1-based source line of the `>` closing the start tag (the
    /// synthetic root-content array anchors there; equal to `line`
    /// for single-line tags, `0` for synthesized tags).
    pub end_line: u32,
}

impl Tag {
    /// `prefix:local`, or bare `local` when unprefixed.
    #[must_use]
    pub fn qualified(&self) -> String {
        if self.prefix.is_empty() {
            self.local.clone()
        } else {
            format!("{}:{}", self.prefix, self.local)
        }
    }
}

/// The seven `parsePrimitive` leaf kinds (`String` … `Function`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimitiveKind {
    String,
    Number,
    Int,
    UInt,
    Boolean,
    Class,
    Function,
}

impl PrimitiveKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            PrimitiveKind::String => "String",
            PrimitiveKind::Number => "Number",
            PrimitiveKind::Int => "int",
            PrimitiveKind::UInt => "uint",
            PrimitiveKind::Boolean => "Boolean",
            PrimitiveKind::Class => "Class",
            PrimitiveKind::Function => "Function",
        }
    }
}

/// One DOM node. `Application` / `Component` / `Anonymous` all come from a
/// generic (`START_ELEMENT`) tag; the variant records which `Grammar.jj`
/// production accepted it (`parseApplicationComponent`,
/// `parseUIComponent`, `parseAnonymousObject`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Application {
        tag: Tag,
        attributes: Vec<Attribute>,
        children: Vec<Node>,
    },
    Component {
        tag: Tag,
        attributes: Vec<Attribute>,
        children: Vec<Node>,
    },
    Anonymous {
        tag: Tag,
        attributes: Vec<Attribute>,
        children: Vec<Node>,
    },
    Script {
        attributes: Vec<Attribute>,
        text: String,
        /// 1-based source line of the first body character (the
        /// CDATA/text token's begin line, `rep/Script.java:37-42`):
        /// body segment 0 sits on this line for ASC fragment errors,
        /// debug-line mapping, and `source` include anchoring.
        line: u32,
    },
    Style {
        attributes: Vec<Attribute>,
        text: String,
        /// 1-based source line of the element's `<` (the `@font-face`
        /// embed `_line` param counts lines forward from here).
        line: u32,
    },
    Metadata {
        attributes: Vec<Attribute>,
        text: String,
        /// 1-based source line of the element's `<`.
        line: u32,
    },
    Declarations {
        children: Vec<Node>,
        /// 1-based source line of the element's `<`.
        line: u32,
    },
    State {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        /// 1-based source line of the element's `<`.
        line: u32,
    },
    Array {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        /// 1-based source line of the element's `<`.
        line: u32,
    },
    Primitive {
        kind: PrimitiveKind,
        attributes: Vec<Attribute>,
        text: String,
        /// 1-based source line of the element's `<` (the builder's
        /// diagnostic line, `PrimitiveBuilder.java:214-230`).
        line: u32,
    },
    Binding {
        attributes: Vec<Attribute>,
        line: u32,
    },
    HttpService {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        /// 1-based source line of the element's `<`.
        line: u32,
    },
    RemoteObject {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        /// 1-based source line of the element's `<`.
        line: u32,
    },
    WebService {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        /// 1-based source line of the element's `<`.
        line: u32,
    },
    Operation {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        /// 1-based source line of the element's `<`.
        line: u32,
    },
    Method {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        /// 1-based source line of the element's `<`.
        line: u32,
    },
    Arguments {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        /// 1-based source line of the element's `<`.
        line: u32,
    },
    Model {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        /// 1-based source line of the element's `<`.
        line: u32,
    },
    Xml {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        /// 1-based source line of the element's `<` (the external-source
        /// diagnostics report here).
        line: u32,
    },
    XmlList {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        /// 1-based source line of the element's `<`.
        line: u32,
    },
    Vector {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        /// 1-based source line of the element's `<`.
        line: u32,
    },
    Library {
        children: Vec<Node>,
        line: u32,
    },
    Definition {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        line: u32,
    },
    Private {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        line: u32,
    },
    DesignLayer {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        /// 1-based source line of the element's `<` (the layer
        /// factory's element line).
        line: u32,
    },
    Reparent {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        /// 1-based source line of the element's `<`.
        line: u32,
    },
    InlineComponent {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        line: u32,
    },
    Request {
        attributes: Vec<Attribute>,
        children: Vec<Node>,
        /// 1-based source line of the element's `<`.
        line: u32,
    },
    Text(String),
}

/// A parsed MXML document: exactly one root component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub root: Node,
    /// First language namespace declared anywhere in the document
    /// (2009, 2006, or FXG 2008; `MxmlScanner.languageNamespace`),
    /// `None` when no prefix mapping names one.
    pub language_namespace: Option<String>,
    /// Processing-instruction data payloads in document order
    /// (`MxmlScanner.processingInstruction` warns per PI and ignores it).
    pub pi_warnings: Vec<String>,
    /// Root element's `xmlns` declarations in order
    /// (`MxmlScanner.startPrefixMapping`): attribute-prefix resolution
    /// needs prefixes that appear only on attributes, which element
    /// tags never record.
    pub prefix_ns: Vec<(String, String)>,
}

impl Document {
    /// Stable indented text dump used by snapshot tests.
    #[must_use]
    pub fn dump(&self) -> String {
        let mut out = String::new();
        out.push_str("Document\n");
        dump_node(&self.root, 1, &mut out);
        out
    }
}

mod dump;

pub(crate) use dump::dump_node;
