// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared XML emission primitives for the XFL
//! writers (the `write*` modules and `publish`):
//! every element is built with the shared printer
//! in its standalone style (double-quoted
//! attributes, no space before `/>`). Element-only
//! bodies ([`container`], [`indented_body`]) are
//! pretty-printed through document indent/hardline
//! layout at a 2-space indent (see [`render`]);
//! text, mixed and CDATA bodies ([`element`],
//! [`text`], [`cdata_element`]) stay inline so
//! whitespace-significant content is preserved
//! byte-for-byte, except where the printer's
//! escaping differs benignly from the old
//! hand-rolled escapers: `'` in an attribute value
//! emits raw instead of `&#x27;`, and `\r` in text
//! emits as `&#xD;` instead of a raw CR (which XML
//! line-end normalization would read back as `\n`);
//! both parse to the same value. Attribute values
//! and text are pre-filtered to XML-1.0-valid
//! characters, preserving the old escapers' drop-
//! invalid behavior (the printer itself emits
//! characters verbatim).

use std::borrow::Cow;

use ash_doc_ir::{Doc, RenderOptions};
use ash_print::xml::{
    XmlPrintOptions, cdata, element as xml_element, element_doc, empty_element_doc,
    print_node_with_options, text_doc,
};

/// One composed XML document fragment (the writer
/// layer's token type).
pub(crate) type Tokens = Doc;

/// The empty fragment (no output).
pub(crate) fn blank() -> Tokens {
    Doc::empty()
}

fn options() -> XmlPrintOptions {
    XmlPrintOptions::standalone()
}

/// One owned `(name, value)` attribute pair;
/// values are passed unescaped (the printer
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

fn attr_refs(attrs: &[Attr]) -> Vec<(&str, &str)> {
    attrs
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect()
}

/// Self-closing element (`<name …/>`).
pub(crate) fn empty(name: &str, attrs: &[Attr]) -> Tokens {
    empty_element_doc(name, &attr_refs(attrs), &options())
}

/// Paired element with the given body
/// (always `<name>…</name>`, even when empty).
pub(crate) fn element(name: &str, attrs: &[Attr], body: &Tokens) -> Tokens {
    element_doc(name, &attr_refs(attrs), body.clone(), &options())
}

/// Element-only body with one child per line:
/// each part sits on its own indented line and
/// the closing tag returns to the parent level.
/// An all-empty parts list yields an empty body
/// (paired `<name></name>`), matching the
/// previous compact shape; empty parts among
/// real ones emit nothing. Callers must only
/// pass element fragments: text/CDATA parts
/// belong in [`element`] bodies, which stay
/// inline.
pub(crate) fn indented_parts(parts: &[Tokens]) -> Tokens {
    let parts: Vec<Tokens> = parts
        .iter()
        .filter(|part| !part.is_empty())
        .cloned()
        .collect();
    if parts.is_empty() {
        return Doc::empty();
    }
    let mut inner = Vec::with_capacity(parts.len() * 2);
    for part in parts {
        inner.push(Doc::hardline());
        inner.push(part);
    }
    Doc::concat([Doc::indent(Doc::concat(inner)), Doc::hardline()])
}

/// Paired element whose body is the
/// concatenation of `children`, one element
/// per indented line (see [`indented_body`]).
/// `children` must be element fragments only.
pub(crate) fn container(name: &str, attrs: &[Attr], children: &[Tokens]) -> Tokens {
    element(name, attrs, &indented_parts(children))
}

/// Concatenate fragments.
pub(crate) fn concat(parts: &[Tokens]) -> Tokens {
    Doc::concat(parts.iter().cloned())
}

/// Escaped character data.
pub(crate) fn text(value: &str) -> Tokens {
    text_doc(&xml_safe(value), &options())
}

/// Raw markup fragment (XML declaration, CDATA
/// sections): trusted, already-escaped source.
pub(crate) fn raw(markup: String) -> Tokens {
    Doc::text(markup)
}

/// `<name><![CDATA[…]]></name>`; embedded
/// `]]>` splits exactly as the hand-built
/// writers did.
pub(crate) fn cdata_element(name: &str, content: &str) -> Tokens {
    let pieces: Vec<&str> = content.split("]]>").collect();
    let last = pieces.len() - 1;
    let children: Vec<_> = pieces
        .iter()
        .enumerate()
        .map(|(i, piece)| {
            let mut text = String::new();
            if i > 0 {
                text.push('>');
            }
            text.push_str(piece);
            if i < last {
                text.push_str("]]");
            }
            cdata::<String>(&text)
        })
        .collect();
    let node = xml_element::<String>(name, &[], children, &options());
    print_node_with_options(&node, &|_: &String| Doc::empty(), &options())
}

/// Render fragments with the default standalone
/// style (no trailing newline added) at a
/// 2-space indent for the stream's indent
/// levels, matching the other generated XML
/// (SWC catalog, link report).
pub(crate) fn render(tokens: &Tokens) -> String {
    tokens.render(&RenderOptions {
        indent_width: 2,
        max_width: usize::MAX,
        ..RenderOptions::default()
    })
}
