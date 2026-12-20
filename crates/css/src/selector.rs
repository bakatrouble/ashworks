//! Flex selector parsing + servo `selectors` bridge.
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
//! The AST converts to servo `selectors` [`Selector`]s so matching runs on
//! the real `selectors::matching` engine. `selectors` 0.43 exposes no
//! public "build from components" constructor (its builder is crate
//! private, unlike the parcel fork), so conversion serializes the AST
//! compound-by-compound and parses it back through the bridge `FlexParser`
//! (see `selector_bridge`); the identifiers are escaped with
//! `cssparser::serialize_identifier`, so the round-trip preserves names
//! exactly.

use cssparser::Parser as CssParser;
use selectors::parser::{ParseRelative, Selector, SelectorList};

use crate::model::{FlexError, NamespaceDecl, ParseWarning};
use crate::selector_bridge::{FlexParser, escape_pseudo_name};

pub use crate::selector_bridge::{FlexAtom, FlexPseudoClass, FlexPseudoElement, FlexSelector};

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

fn serialize_ident(name: &str) -> String {
    let mut out = String::new();
    match cssparser::serialize_identifier(name, &mut out) {
        Ok(()) => out,
        Err(_) => name.to_string(),
    }
}

impl SelectorAst {
    /// Convert to a servo `selectors` selector by serializing the AST and
    /// parsing it back through the bridge `FlexParser` (0.43 has no public
    /// build-from-components constructor). Unknown namespace prefixes
    /// degrade to a local-name match with a warning (Java:
    /// `UnresolvedQualifiedTypeSelector`), mirroring `convertTypeSelector`.
    pub fn to_selectors(
        &self,
        namespaces: &[NamespaceDecl],
        warnings: &mut Vec<ParseWarning>,
        line: u32,
    ) -> Result<Selector<FlexSelector>, FlexError> {
        let mut text = String::new();
        for (i, part) in self.parts.iter().enumerate() {
            if i > 0 {
                text.push(' ');
            }
            text.push_str(&serialize_compound(part, namespaces, warnings, line));
        }
        let parser = FlexParser::new(namespaces);
        let list = SelectorList::<FlexSelector>::parse(
            &parser,
            &mut CssParser::new(&text),
            ParseRelative::No,
        )
        .map_err(|_| FlexError::SelectorNotSupported(text.clone()))?;
        match list.slice().first() {
            Some(selector) => Ok(selector.clone()),
            None => Err(FlexError::SelectorNotSupported(text)),
        }
    }
}

fn serialize_compound(
    part: &CompoundSelector,
    namespaces: &[NamespaceDecl],
    warnings: &mut Vec<ParseWarning>,
    line: u32,
) -> String {
    let mut out = String::new();
    let mut namespace_written = false;
    if let Some(prefix) = &part.ns_prefix {
        if prefix == "*" {
            out.push_str("*|");
            namespace_written = true;
        } else if namespaces
            .iter()
            .any(|n| n.prefix.as_deref() == Some(prefix.as_str()))
        {
            out.push_str(&serialize_ident(prefix));
            out.push('|');
            namespace_written = true;
        } else {
            // Java logs UnresolvedQualifiedTypeSelector and keeps the local name.
            warnings.push(ParseWarning::new(
                line,
                format!("unresolved namespace prefix '{prefix}', matching by local name"),
            ));
        }
    }
    if part.universal {
        out.push('*');
    } else if let Some(local) = &part.type_name {
        out.push_str(&serialize_ident(local));
    } else if namespace_written {
        // `ns|.class`: the parser needs a qualified name after `|`. The
        // universal type matches the same elements (and adds no
        // specificity), preserving the old namespace+class components.
        out.push('*');
    }
    for class in &part.classes {
        out.push('.');
        out.push_str(&serialize_ident(class));
    }
    if let Some(id) = &part.id {
        out.push('#');
        out.push_str(&serialize_ident(id));
    }
    for pseudo in &part.pseudo_classes {
        out.push(':');
        out.push_str(&serialize_ident(&escape_pseudo_name(pseudo)));
    }
    out
}
