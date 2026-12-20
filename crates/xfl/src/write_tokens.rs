// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared genco-xml emission primitives for the
//! XFL writers (the `write*` modules and
//! `publish`): every element is a genco-xml
//! `Element`/`EmptyElement` formatted with the
//! default style (double-quoted attributes, no
//! space before `/>`), so the compact authored
//! shape (`<tag a="1"/>`, no layout whitespace)
//! is preserved byte-for-byte except where
//! genco-xml's escaping differs benignly from
//! the old hand-rolled escapers: `'` in an
//! attribute value now emits raw instead of
//! `&#x27;`, and `\r` in text emits as `&#xD;`
//! instead of a raw CR (which XML line-end
//! normalization would read back as `\n`); both
//! parse to the same value. Attribute values
//! and text are pre-filtered to XML-1.0-valid
//! characters, preserving the old escapers'
//! drop-invalid behavior (genco-xml itself
//! emits characters verbatim).

use std::borrow::Cow;

use genco_lang_xml::{Element, EmptyElement, FormatOptions, OwnedAttribute, Text, Tokens};

/// One owned `(name, value)` attribute pair;
/// values are passed unescaped (genco-xml
/// escapes them on emit).
pub(crate) type Attr = (String, String);

/// XML 1.0 valid character (Java `Helper`
/// sister check).
fn is_valid_xml_char(ch: char) -> bool {
    matches!(ch, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}')
}

/// Drop XML-1.0-invalid characters (the old
/// hand-rolled escapers' behavior); borrowed
/// when the value is already clean.
pub(crate) fn xml_safe(value: &str) -> Cow<'_, str> {
    if value.chars().all(is_valid_xml_char) {
        Cow::Borrowed(value)
    } else {
        Cow::Owned(value.chars().filter(|&ch| is_valid_xml_char(ch)).collect())
    }
}

/// Build one attribute pair (value sanitized
/// to XML-1.0-valid characters).
pub(crate) fn pair(name: &str, value: &str) -> Attr {
    (name.to_string(), xml_safe(value).into_owned())
}

/// Push an optional typed attribute.
pub(crate) fn push_opt(attrs: &mut Vec<Attr>, name: &str, value: Option<&str>) {
    if let Some(value) = value {
        attrs.push(pair(name, value));
    }
}

/// Attributes of `raw` in map order, skipping
/// keys in `exclude` (typed fields written
/// separately, so parsed raw maps do not
/// duplicate them).
pub(crate) fn attrs_excluding(raw: &crate::model::RawAttrs, exclude: &[&str]) -> Vec<Attr> {
    raw.iter()
        .filter(|(name, _)| !exclude.contains(&name.as_str()))
        .map(|(name, value)| pair(name, value))
        .collect()
}

/// All attributes of `raw` in map order.
pub(crate) fn attrs_of(raw: &crate::model::RawAttrs) -> Vec<Attr> {
    attrs_excluding(raw, &[])
}

fn owned(attrs: &[Attr]) -> Vec<OwnedAttribute> {
    attrs
        .iter()
        .map(|(name, value)| OwnedAttribute {
            name: name.clone(),
            value: value.clone(),
        })
        .collect()
}

/// Self-closing element (`<name …/>`) as tokens.
pub(crate) fn empty(name: &str, attrs: &[Attr]) -> Tokens {
    let mut tokens = Tokens::new();
    tokens.append(EmptyElement {
        name: name.to_string(),
        attributes: owned(attrs),
    });
    tokens
}

/// Paired element with the given body tokens
/// (always `<name>…</name>`, even when empty).
pub(crate) fn element(name: &str, attrs: &[Attr], body: &Tokens) -> Tokens {
    let mut tokens = Tokens::new();
    tokens.append(Element {
        name: name.to_string(),
        attributes: owned(attrs),
        body: body.clone(),
    });
    tokens
}

/// Paired element whose body is the
/// concatenation of `children` (no layout
/// whitespace, matching the authored shape).
pub(crate) fn container(name: &str, attrs: &[Attr], children: &[Tokens]) -> Tokens {
    let mut body = Tokens::new();
    for child in children {
        body.append(child.clone());
    }
    element(name, attrs, &body)
}

/// Concatenate token streams.
pub(crate) fn concat(parts: &[Tokens]) -> Tokens {
    let mut body = Tokens::new();
    for part in parts {
        body.append(part.clone());
    }
    body
}

/// Escaped character data.
pub(crate) fn text(value: &str) -> Tokens {
    Text::tokens(&xml_safe(value))
}

/// Raw markup fragment (XML declaration, CDATA
/// sections): trusted, already-escaped source.
pub(crate) fn raw(markup: String) -> Tokens {
    let mut tokens = Tokens::new();
    tokens.append(markup);
    tokens
}

/// `<name><![CDATA[…]]></name>`; embedded
/// `]]>` splits exactly as the hand-built
/// writers did.
pub(crate) fn cdata_element(name: &str, content: &str) -> Tokens {
    let safe = content.replace("]]>", "]]]]><![CDATA[>");
    element(name, &[], &raw(format!("<![CDATA[{safe}]]>")))
}

/// Format tokens with the default genco-xml
/// style (no trailing newline added).
pub(crate) fn render(tokens: &Tokens) -> String {
    // In-memory `String` writer: formatting
    // cannot fail on IO.
    FormatOptions::default().format(tokens).unwrap_or_default()
}
