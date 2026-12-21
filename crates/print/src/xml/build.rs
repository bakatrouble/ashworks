//! Generation builders over the XML tree and document IR:
//! decoded-value element/text construction (values are
//! escaped by the printer) and document-fragment element
//! composition for token-stream-shaped callers.

use super::{XmlPrintOptions, print_node_with_options};
use ash_ast::xml::{XmlAttr, XmlAttrValue, XmlElement, XmlName, XmlNode, XmlQName, XmlRange};
use ash_doc_ir::Doc;

/// One decoded text node (generation trees).
#[must_use]
pub fn text<H>(value: &str) -> XmlNode<H> {
    XmlNode::Text {
        decoded: value.to_string(),
        span: XmlRange::ZERO,
    }
}

/// One verbatim markup node (generation trees).
#[must_use]
pub fn raw<H>(value: &str) -> XmlNode<H> {
    XmlNode::raw(value.to_string())
}

/// One CDATA node (generation trees); the inner text is
/// emitted verbatim, so callers split embedded `]]>`
/// themselves.
#[must_use]
pub fn cdata<H>(value: &str) -> XmlNode<H> {
    XmlNode::CData {
        text: value.to_string(),
        span: XmlRange::ZERO,
    }
}

fn builder_attrs<H>(attrs: &[(&str, &str)], options: &XmlPrintOptions) -> Vec<XmlAttr<H>> {
    attrs
        .iter()
        .map(|(name, value)| XmlAttr {
            name: XmlName::Named(XmlQName::from_written(name)),
            value: Some(XmlAttrValue::Quoted {
                decoded: (*value).to_string(),
                quote: options.builder_quote(),
            }),
            span: XmlRange::ZERO,
        })
        .collect()
}

/// A paired element (`<name attrs>children</name>`) for
/// generation trees. `name` splits at its first colon.
#[must_use]
pub fn element<H>(
    name: &str,
    attrs: &[(&str, &str)],
    children: Vec<XmlNode<H>>,
    options: &XmlPrintOptions,
) -> XmlNode<H> {
    XmlNode::Element(Box::new(XmlElement {
        name: XmlName::Named(XmlQName::from_written(name)),
        attrs: builder_attrs(attrs, options),
        children,
        self_closing: false,
        close_name: Some(XmlName::Named(XmlQName::from_written(name))),
        recovered: false,
        span: XmlRange::ZERO,
    }))
}

/// A self-closing element (`<name attrs/>`) for generation trees.
#[must_use]
pub fn empty_element<H>(
    name: &str,
    attrs: &[(&str, &str)],
    options: &XmlPrintOptions,
) -> XmlNode<H> {
    XmlNode::Element(Box::new(XmlElement {
        name: XmlName::Named(XmlQName::from_written(name)),
        attrs: builder_attrs(attrs, options),
        children: Vec::new(),
        self_closing: true,
        close_name: None,
        recovered: false,
        span: XmlRange::ZERO,
    }))
}

/// Escaped character data as a document fragment.
#[must_use]
pub fn text_doc(value: &str, options: &XmlPrintOptions) -> Doc {
    print_node_with_options(&text::<String>(value), &|_| Doc::empty(), options)
}

/// Verbatim markup as a document fragment.
#[must_use]
pub fn raw_doc(value: &str) -> Doc {
    Doc::text(value.to_string())
}

/// A paired element whose body is an already-built document
/// fragment (compositional callers that assemble `Doc`s rather
/// than trees).
#[must_use]
pub fn element_doc(
    name: &str,
    attrs: &[(&str, &str)],
    body: Doc,
    options: &XmlPrintOptions,
) -> Doc {
    let mut bare = options.clone();
    bare.hole_braces = false;
    let node = element::<Doc>(name, attrs, vec![XmlNode::Hole(body)], options);
    print_node_with_options(&node, &|doc| doc.clone(), &bare)
}

/// A self-closing element as a document fragment.
#[must_use]
pub fn empty_element_doc(name: &str, attrs: &[(&str, &str)], options: &XmlPrintOptions) -> Doc {
    print_node_with_options(
        &empty_element::<String>(name, attrs, options),
        &|_| Doc::empty(),
        options,
    )
}
