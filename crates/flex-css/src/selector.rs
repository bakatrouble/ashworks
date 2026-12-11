//! Flex selector parsing + `parcel_selectors` bridge.
//!
//! Java side: SAC `SelectorList` → `StyleModule.convertSelector` →
//! `StyleSelector` (`value` + `StyleCondition{class,id,pseudo}` + `ancestor`).
//!
//! Supported (the Flex advanced-selector subset):
//! `ns|Type`, `Type`, `*`, `.class`, `#id`, `:pseudo`, compounds like
//! `Button.bold:up`, descendant chains (`Panel Button`), comma groups.
//! Everything else (`>`, `+`, `~`, `[attr]`, `:not()`, `::pseudo-element`,
//! ...) is rejected with [`FlexError::SelectorNotSupported`], mirroring
//! `SelectorTypeNotSupported` / `ConditionTypeNotSupported`.
//!
//! The AST converts to `parcel_selectors` [`Selector`]s (built via
//! `Selector::from(Vec<Component>)`, no CSS token stream crosses the
//! `cssparser` 0.37/0.38 boundary) so matching runs on the real
//! `parcel_selectors::matching` engine.

use std::borrow::Borrow;
use std::fmt;

use parcel_selectors::parser::{Combinator, Component, LocalName as ParcelLocalName, Selector};

use crate::model::{FlexError, NamespaceDecl, ParseWarning};

// ---------------------------------------------------------------------------
// AST
// ---------------------------------------------------------------------------

/// One comma-separated selector: compounds joined by descendants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectorAst {
    /// Left-to-right; a single entry = simple/conditional selector.
    pub parts: Vec<CompoundSelector>,
}

/// One compound: optional namespaced type plus class/id/pseudo conditions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompoundSelector {
    /// `mx` in `mx|Button`; `*` in `*|Button` means any namespace.
    pub ns_prefix: Option<String>,
    /// Type name, or `None` for `.class`-only selectors. `*` if universal.
    pub type_name: Option<String>,
    pub universal: bool,
    pub classes: Vec<String>,
    pub id: Option<String>,
    pub pseudo_classes: Vec<String>,
}

impl CompoundSelector {
    /// Subject used for `StyleDef` grouping: the right-most type name
    /// (Java: `StyleDeclaration.subject`).
    #[must_use]
    pub fn subject(&self) -> &str {
        self.type_name.as_deref().unwrap_or("")
    }
}

/// Parse a full comma-separated selector prelude.
pub fn parse_selector_list(prelude: &str) -> Result<Vec<SelectorAst>, FlexError> {
    let mut out = Vec::new();
    for part in split_top_level(prelude, ',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        out.push(parse_single_selector(part)?);
    }
    if out.is_empty() {
        return Err(FlexError::SelectorNotSupported(prelude.to_string()));
    }
    Ok(out)
}

fn parse_single_selector(selector: &str) -> Result<SelectorAst, FlexError> {
    let mut parts = Vec::new();
    for compound in selector.split_whitespace() {
        parts.push(parse_compound(compound)?);
    }
    if parts.is_empty() {
        return Err(FlexError::SelectorNotSupported(selector.to_string()));
    }
    Ok(SelectorAst { parts })
}

fn parse_compound(compound: &str) -> Result<CompoundSelector, FlexError> {
    let unsupported = || FlexError::SelectorNotSupported(compound.to_string());
    // Reject combinators / attribute selectors up front.
    if compound.contains(['>', '+', '~', '[', ']', '(', ')']) {
        return Err(unsupported());
    }

    let mut rest = compound;
    // Optional `prefix|` (or `*|`).
    let mut ns_prefix: Option<String> = None;
    if let Some(bar) = rest.find('|') {
        let (prefix, after) = rest.split_at(bar);
        if prefix.is_empty() || after.len() < 2 {
            return Err(unsupported());
        }
        ns_prefix = Some(prefix.to_string());
        rest = &after[1..];
        if rest.is_empty() {
            return Err(unsupported());
        }
    }

    // Optional type or `*`, then `.class` / `#id` / `:pseudo` conditions.
    let mut type_name: Option<String> = None;
    let mut universal = false;
    let type_end = rest.find(['.', '#', ':']).unwrap_or(rest.len());
    let (head, mut tail) = rest.split_at(type_end);
    if !head.is_empty() {
        if head == "*" {
            universal = true;
        } else if is_ident(head) {
            type_name = Some(head.to_string());
        } else {
            return Err(unsupported());
        }
    }

    let mut classes = Vec::new();
    let mut id: Option<String> = None;
    let mut pseudo_classes = Vec::new();
    while !tail.is_empty() {
        let (kind, after) = tail.split_at(1);
        let end = after.find(['.', '#', ':']).unwrap_or(after.len());
        let name = &after[..end];
        if !is_ident(name) {
            return Err(unsupported());
        }
        match kind {
            "." => classes.push(name.to_string()),
            "#" => {
                if id.is_some() {
                    return Err(unsupported());
                }
                id = Some(name.to_string());
            }
            ":" => {
                if after[end..].starts_with(':') {
                    return Err(unsupported()); // `::pseudo-element`
                }
                pseudo_classes.push(name.to_string());
            }
            _ => return Err(unsupported()),
        }
        tail = &after[end..];
    }

    if type_name.is_none()
        && !universal
        && classes.is_empty()
        && id.is_none()
        && pseudo_classes.is_empty()
    {
        return Err(unsupported());
    }
    Ok(CompoundSelector {
        ns_prefix,
        type_name,
        universal,
        classes,
        id,
        pseudo_classes,
    })
}

fn is_ident(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || !c.is_ascii())
}

/// Split on a delimiter, ignoring delimiters inside `()` and quotes.
fn split_top_level(s: &str, delim: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut start = 0;
    for (i, c) in s.char_indices() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if c == delim && depth == 0 => {
                parts.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&s[start..]);
    parts
}

// ---------------------------------------------------------------------------
// parcel_selectors bridge
// ---------------------------------------------------------------------------

/// Atomic string for all `SelectorImpl` string-ish associated types.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct FlexAtom(pub String);

impl Borrow<str> for FlexAtom {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl<'i> From<cssparser_0_37::CowRcStr<'i>> for FlexAtom {
    fn from(s: cssparser_0_37::CowRcStr<'i>) -> Self {
        Self(s.to_string())
    }
}

impl cssparser_0_37::ToCss for FlexAtom {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        cssparser_0_37::serialize_identifier(&self.0, dest)
    }
}

/// Non-tree-structural pseudo-class: a Flex view state (`:up`, `:over`, ...).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FlexPseudoClass(pub String);

impl cssparser_0_37::ToCss for FlexPseudoClass {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        dest.write_char(':')?;
        cssparser_0_37::serialize_identifier(&self.0, dest)
    }
}

impl parcel_selectors::parser::NonTSPseudoClass<'_> for FlexPseudoClass {
    type Impl = FlexSelector;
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

impl cssparser_0_37::ToCss for FlexPseudoElement {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        dest.write_str("::flex-none")
    }
}

impl parcel_selectors::parser::PseudoElement<'_> for FlexPseudoElement {
    type Impl = FlexSelector;
}

/// Vendor prefix slot; never populated (no `:is()`/`:-moz-*` support).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FlexVendorPrefix;

impl cssparser_0_37::ToCss for FlexVendorPrefix {
    fn to_css<W: fmt::Write>(&self, _dest: &mut W) -> fmt::Result {
        Ok(())
    }
}

/// `SelectorImpl` for Flex matching. Namespace URLs are the raw `@namespace`
/// URIs; the borrowed forms are plain `str` so owned atoms work with any
/// selector lifetime (we build `'static` selectors from owned data).
#[derive(Clone, Debug)]
pub struct FlexSelector;

impl parcel_selectors::parser::SelectorImpl<'_> for FlexSelector {
    type ExtraMatchingData = ();
    type AttrValue = FlexAtom;
    type Identifier = FlexAtom;
    type LocalName = FlexAtom;
    type NamespaceUrl = FlexAtom;
    type NamespacePrefix = FlexAtom;
    type BorrowedNamespaceUrl = str;
    type BorrowedLocalName = str;
    type NonTSPseudoClass = FlexPseudoClass;
    type VendorPrefix = FlexVendorPrefix;
    type PseudoElement = FlexPseudoElement;
}

impl SelectorAst {
    /// Convert to a `parcel_selectors` selector. Unknown namespace prefixes
    /// degrade to a local-name match with a warning (Java:
    /// `UnresolvedQualifiedTypeSelector`), mirroring `convertTypeSelector`.
    pub fn to_parcel(
        &self,
        namespaces: &[NamespaceDecl],
        warnings: &mut Vec<ParseWarning>,
        line: u32,
    ) -> Result<Selector<'static, FlexSelector>, FlexError> {
        let mut components: Vec<Component<'static, FlexSelector>> = Vec::new();
        for (i, part) in self.parts.iter().enumerate() {
            if i > 0 {
                components.push(Component::Combinator(Combinator::Descendant));
            }
            push_compound(part, namespaces, warnings, line, &mut components);
        }
        Ok(Selector::from(components))
    }
}

fn push_compound(
    part: &CompoundSelector,
    namespaces: &[NamespaceDecl],
    warnings: &mut Vec<ParseWarning>,
    line: u32,
    out: &mut Vec<Component<'static, FlexSelector>>,
) {
    if let Some(prefix) = &part.ns_prefix {
        if prefix == "*" {
            out.push(Component::ExplicitAnyNamespace);
        } else if let Some(uri) = namespaces
            .iter()
            .find(|n| n.prefix.as_deref() == Some(prefix))
            .map(|n| n.uri.clone())
        {
            out.push(Component::Namespace(
                FlexAtom(prefix.clone()),
                FlexAtom(uri),
            ));
        } else {
            // Java logs UnresolvedQualifiedTypeSelector and keeps the local name.
            warnings.push(ParseWarning::new(
                line,
                format!("unresolved namespace prefix '{prefix}', matching by local name"),
            ));
        }
    }
    if part.universal {
        out.push(Component::ExplicitUniversalType);
    } else if let Some(local) = &part.type_name {
        out.push(Component::LocalName(ParcelLocalName {
            name: FlexAtom(local.clone()),
            lower_name: FlexAtom(local.to_ascii_lowercase()),
        }));
    }
    for class in &part.classes {
        out.push(Component::Class(FlexAtom(class.clone())));
    }
    if let Some(id) = &part.id {
        out.push(Component::ID(FlexAtom(id.clone())));
    }
    for pseudo in &part.pseudo_classes {
        out.push(Component::NonTSPseudoClass(FlexPseudoClass(pseudo.clone())));
    }
}
