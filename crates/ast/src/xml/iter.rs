//! Hole traversal and mapping over [`XmlDoc`]: holes in document
//! order (element name, attributes in order, children, close
//! name), which is the order the E4X scanner meets `{…}` sources
//! and the order node numbering assigns embedded expressions.

use super::node::{XmlAttrValue, XmlDoc, XmlElement, XmlFragment, XmlName, XmlNode};

impl<H> XmlDoc<H> {
    /// Every hole in document order.
    #[must_use]
    pub fn holes(&self) -> Holes<'_, H> {
        let mut out = Vec::new();
        collect_node_holes(&self.root, &mut |hole| out.push(hole));
        Holes {
            iter: out.into_iter(),
        }
    }

    /// Every hole mutably in document order.
    #[must_use]
    pub fn holes_mut(&mut self) -> HolesMut<'_, H> {
        let mut out = Vec::new();
        collect_node_holes_mut(&mut self.root, &mut |hole| out.push(hole));
        HolesMut {
            iter: out.into_iter(),
        }
    }

    /// Map every hole through `f`, preserving tree shape and
    /// ranges (the lexer-to-parser snippet conversion turns
    /// embedded sources into expressions this way).
    #[must_use]
    pub fn map<U>(self, f: &mut dyn FnMut(H) -> U) -> XmlDoc<U> {
        XmlDoc {
            span: self.span,
            root: map_node(self.root, f),
        }
    }
}

/// Document-order hole iterator (see [`XmlDoc::holes`]).
pub struct Holes<'a, H> {
    iter: std::vec::IntoIter<&'a H>,
}

impl<'a, H> Iterator for Holes<'a, H> {
    type Item = &'a H;

    fn next(&mut self) -> Option<Self::Item> {
        self.iter.next()
    }
}

/// Mutable document-order hole iterator (see
/// [`XmlDoc::holes_mut`]).
pub struct HolesMut<'a, H> {
    iter: std::vec::IntoIter<&'a mut H>,
}

impl<'a, H> Iterator for HolesMut<'a, H> {
    type Item = &'a mut H;

    fn next(&mut self) -> Option<Self::Item> {
        self.iter.next()
    }
}

fn collect_name_holes<'a, H>(name: &'a XmlName<H>, out: &mut dyn FnMut(&'a H)) {
    if let XmlName::Computed(hole) = name {
        out(hole);
    }
}

fn collect_node_holes<'a, H>(node: &'a XmlNode<H>, out: &mut dyn FnMut(&'a H)) {
    match node {
        XmlNode::Hole(hole) => out(hole),
        XmlNode::Element(element) => collect_element_holes(element, out),
        XmlNode::Fragment(fragment) => {
            for child in &fragment.children {
                collect_node_holes(child, out);
            }
            if let Some(name) = &fragment.close_name {
                collect_name_holes(name, out);
            }
        }
        XmlNode::Text { .. }
        | XmlNode::CData { .. }
        | XmlNode::Comment { .. }
        | XmlNode::Pi { .. }
        | XmlNode::Decl { .. }
        | XmlNode::Raw { .. } => {}
    }
}

fn collect_element_holes<'a, H>(element: &'a XmlElement<H>, out: &mut dyn FnMut(&'a H)) {
    collect_name_holes(&element.name, out);
    for attr in &element.attrs {
        collect_name_holes(&attr.name, out);
        if let Some(XmlAttrValue::Hole(hole)) = &attr.value {
            out(hole);
        }
    }
    for child in &element.children {
        collect_node_holes(child, out);
    }
    if let Some(name) = &element.close_name {
        collect_name_holes(name, out);
    }
}

fn collect_name_holes_mut<'a, H>(name: &'a mut XmlName<H>, out: &mut dyn FnMut(&'a mut H)) {
    if let XmlName::Computed(hole) = name {
        out(hole);
    }
}

fn collect_node_holes_mut<'a, H>(node: &'a mut XmlNode<H>, out: &mut dyn FnMut(&'a mut H)) {
    match node {
        XmlNode::Hole(hole) => out(hole),
        XmlNode::Element(element) => collect_element_holes_mut(element, out),
        XmlNode::Fragment(fragment) => {
            for child in &mut fragment.children {
                collect_node_holes_mut(child, out);
            }
            if let Some(name) = &mut fragment.close_name {
                collect_name_holes_mut(name, out);
            }
        }
        XmlNode::Text { .. }
        | XmlNode::CData { .. }
        | XmlNode::Comment { .. }
        | XmlNode::Pi { .. }
        | XmlNode::Decl { .. }
        | XmlNode::Raw { .. } => {}
    }
}

fn collect_element_holes_mut<'a, H>(
    element: &'a mut XmlElement<H>,
    out: &mut dyn FnMut(&'a mut H),
) {
    collect_name_holes_mut(&mut element.name, out);
    for attr in &mut element.attrs {
        collect_name_holes_mut(&mut attr.name, out);
        if let Some(XmlAttrValue::Hole(hole)) = &mut attr.value {
            out(hole);
        }
    }
    for child in &mut element.children {
        collect_node_holes_mut(child, out);
    }
    if let Some(name) = &mut element.close_name {
        collect_name_holes_mut(name, out);
    }
}

fn map_node<H, U>(node: XmlNode<H>, f: &mut dyn FnMut(H) -> U) -> XmlNode<U> {
    match node {
        XmlNode::Element(element) => XmlNode::Element(Box::new(XmlElement {
            name: map_name(element.name, f),
            attrs: element
                .attrs
                .into_iter()
                .map(|attr| super::node::XmlAttr {
                    name: map_name(attr.name, f),
                    value: attr.value.map(|value| match value {
                        XmlAttrValue::Quoted { decoded, quote } => {
                            XmlAttrValue::Quoted { decoded, quote }
                        }
                        XmlAttrValue::Hole(hole) => XmlAttrValue::Hole(f(hole)),
                    }),
                    span: attr.span,
                })
                .collect(),
            children: element
                .children
                .into_iter()
                .map(|child| map_node(child, f))
                .collect(),
            self_closing: element.self_closing,
            close_name: element.close_name.map(|name| map_name(name, f)),
            recovered: element.recovered,
            span: element.span,
        })),
        XmlNode::Fragment(fragment) => XmlNode::Fragment(Box::new(XmlFragment {
            children: fragment
                .children
                .into_iter()
                .map(|child| map_node(child, f))
                .collect(),
            close_name: fragment.close_name.map(|name| map_name(name, f)),
            recovered: fragment.recovered,
            span: fragment.span,
        })),
        XmlNode::Text { decoded, span } => XmlNode::Text { decoded, span },
        XmlNode::CData { text, span } => XmlNode::CData { text, span },
        XmlNode::Comment { text, span } => XmlNode::Comment { text, span },
        XmlNode::Pi { text, span } => XmlNode::Pi { text, span },
        XmlNode::Decl { text, span } => XmlNode::Decl { text, span },
        XmlNode::Raw { text, span } => XmlNode::Raw { text, span },
        XmlNode::Hole(hole) => XmlNode::Hole(f(hole)),
    }
}

fn map_name<H, U>(name: XmlName<H>, f: &mut dyn FnMut(H) -> U) -> XmlName<U> {
    match name {
        XmlName::Named(qname) => XmlName::Named(qname),
        XmlName::Computed(hole) => XmlName::Computed(f(hole)),
        XmlName::Empty => XmlName::Empty,
    }
}
