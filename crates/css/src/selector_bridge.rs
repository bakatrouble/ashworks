//! Servo `selectors` 0.43 bridge for Flex matching: the `SelectorImpl`
//! atom types and the `Parser` used by
//! [`SelectorAst::to_selectors`](crate::selector::SelectorAst::to_selectors).

use std::borrow::Borrow;
use std::fmt;

use cssparser::ToCss;
use selectors::parser::{Parser as SelectorParser, SelectorParseErrorKind};

use crate::model::NamespaceDecl;

/// Atomic string for all `SelectorImpl` string-ish associated types.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct FlexAtom(pub String);

impl Borrow<str> for FlexAtom {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl From<&str> for FlexAtom {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

impl From<String> for FlexAtom {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl ToCss for FlexAtom {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        cssparser::serialize_identifier(&self.0, dest)
    }
}

impl precomputed_hash::PrecomputedHash for FlexAtom {
    /// FNV-1a over the atom bytes. The hash only has to agree between the
    /// selector side (`AncestorHashes`) and the element side within one
    /// matching run; a stable content hash keeps both sides consistent
    /// without interning.
    fn precomputed_hash(&self) -> u32 {
        let mut hash: u32 = 0x811c_9dc5;
        for byte in self.0.as_bytes() {
            hash ^= u32::from(*byte);
            hash = hash.wrapping_mul(0x0100_0193);
        }
        hash
    }
}

/// Non-tree-structural pseudo-class: a Flex view state (`:up`, `:over`, ...).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FlexPseudoClass(pub String);

impl ToCss for FlexPseudoClass {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        dest.write_char(':')?;
        cssparser::serialize_identifier(&self.0, dest)
    }
}

impl selectors::parser::NonTSPseudoClass for FlexPseudoClass {
    fn is_active_or_hover(&self) -> bool {
        false
    }
    fn is_user_action_state(&self) -> bool {
        false
    }
}

/// Pseudo-elements are unsupported in Flex CSS; the type exists only to
/// satisfy the `SelectorImpl` bound and is never constructed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FlexPseudoElement;

impl ToCss for FlexPseudoElement {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        dest.write_str("::flex-none")
    }
}

impl selectors::parser::PseudoElement for FlexPseudoElement {}

/// `SelectorImpl` for Flex matching. Namespace URLs are the raw `@namespace`
/// URIs; the borrowed forms are plain `str` (atoms are owned `String`s, so
/// borrowed lookups never tie a selector to a parse lifetime).
#[derive(Clone, Debug)]
pub struct FlexSelector;

impl selectors::parser::SelectorImpl for FlexSelector {
    type ExtraMatchingData<'a> = std::marker::PhantomData<&'a ()>;
    type AttrValue = FlexAtom;
    type Identifier = FlexAtom;
    type LocalName = FlexAtom;
    type NamespaceUrl = FlexAtom;
    type NamespacePrefix = FlexAtom;
    type BorrowedNamespaceUrl = str;
    type BorrowedLocalName = str;
    type NonTSPseudoClass = FlexPseudoClass;
    type PseudoElement = FlexPseudoElement;
}

/// `selectors::parser::Parser` for the round-trip parse in
/// [`SelectorAst::to_selectors`](crate::selector::SelectorAst::to_selectors).
/// No default namespace (Flex type selectors
/// without a prefix match any namespace, as before), every pseudo-class is
/// a Flex view state, pseudo-elements stay unsupported.
pub(crate) struct FlexParser<'a> {
    namespaces: &'a [NamespaceDecl],
}

impl<'a> FlexParser<'a> {
    pub(crate) fn new(namespaces: &'a [NamespaceDecl]) -> Self {
        Self { namespaces }
    }
}

impl SelectorParser<'_> for FlexParser<'_> {
    type Impl = FlexSelector;
    type Error = SelectorParseErrorKind;

    fn parse_non_ts_pseudo_class(
        &self,
        name: &str,
    ) -> Result<FlexPseudoClass, cssparser::ParseError<SelectorParseErrorKind>> {
        Ok(FlexPseudoClass(unescape_pseudo_name(name)))
    }

    fn namespace_for_prefix(&self, prefix: &FlexAtom) -> Option<FlexAtom> {
        self.namespaces
            .iter()
            .find(|n| n.prefix.as_deref() == Some(prefix.0.as_str()))
            .map(|n| FlexAtom(n.uri.clone()))
    }
}

/// Names the `selectors` parser routes away from
/// `parse_non_ts_pseudo_class`: the tree-structural simple pseudo-classes
/// (`:root`, `:first-child`, ...) and the CSS2 single-colon
/// pseudo-elements (`:before`, ...). A Flex pseudo-class is a view-state
/// name, never structural, so matching must still see it as a plain state
/// (the pre-0.43 manual component build did exactly that).
const STRUCTURAL_PSEUDO_NAMES: [&str; 13] = [
    "first-child",
    "last-child",
    "only-child",
    "root",
    "empty",
    "scope",
    "first-of-type",
    "last-of-type",
    "only-of-type",
    "before",
    "after",
    "first-line",
    "first-letter",
];

/// Escape a state name the parser would intercept structurally: prefix one
/// `-`. Leading-`-` names get the same prefix so decoding (strip one `-`)
/// stays injective.
pub(crate) fn escape_pseudo_name(name: &str) -> String {
    let structural = STRUCTURAL_PSEUDO_NAMES
        .iter()
        .any(|n| n.eq_ignore_ascii_case(name));
    if structural || name.starts_with('-') {
        format!("-{name}")
    } else {
        name.to_string()
    }
}

fn unescape_pseudo_name(name: &str) -> String {
    match name.strip_prefix('-') {
        Some(rest) => rest.to_string(),
        None => name.to_string(),
    }
}
