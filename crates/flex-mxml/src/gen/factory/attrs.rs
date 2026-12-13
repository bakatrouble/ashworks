//! MXML 4 attribute filtering shared by the factory path.
//!
//! Java: `ComponentBuilder.qualifiedAttribute`. A prefixed attribute whose
//! namespace is neither the document language namespace nor the component
//! node's own namespace is a private annotation: the builder ignores it
//! (e.g. `xml:space`, which SAX binds to the builtin XML namespace without
//! a `startPrefixMapping` event). Unresolved prefixes are kept so they
//! still reach the unknown-attribute diagnostic.

use crate::dom::Attribute;

use super::super::names::MXML_2009;
use super::super::values::is_binding_value;

/// Whether an id-less component must be promoted to a member: it is a
/// binding endpoint, and `_bindingsSetup` cannot see constructor locals
/// (the reference auto-generates `_Class_TagN`). Event endpoints do NOT
/// promote (the reference wires those through `___Class_TagN_event`).
#[must_use]
pub(crate) fn is_endpoint(attributes: &[Attribute]) -> bool {
    attributes
        .iter()
        .any(|a| is_binding_value(&a.value) && a.name != "id" && a.name != "implements")
}

/// Drop foreign-namespace attributes (MXML 4 only; 2006 rejects them
/// downstream instead).
#[must_use]
pub(crate) fn document_attributes(
    attributes: &[Attribute],
    prefix_ns: &[(String, String)],
    is_2006: bool,
    element_ns: &str,
) -> Vec<Attribute> {
    if is_2006 {
        return attributes.to_vec();
    }
    attributes
        .iter()
        .filter(|attr| !is_foreign(attr, prefix_ns, element_ns))
        .cloned()
        .collect()
}

fn is_foreign(attr: &Attribute, prefix_ns: &[(String, String)], element_ns: &str) -> bool {
    let Some((prefix, _local)) = attr.name.split_once(':') else {
        return false;
    };
    if prefix.is_empty() {
        return false;
    }
    let uri = prefix_ns
        .iter()
        .find(|(p, _)| p == prefix)
        .map_or("", |(_, uri)| uri.as_str());
    !uri.is_empty() && uri != element_ns && uri != MXML_2009
}
