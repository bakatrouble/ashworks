//! The shared XML tree: [`XmlNode`] / [`XmlDoc`], generic over
//! `{…}` holes, for E4X literals and standalone XML alike.
//!
//! Names are kept as written (prefix + local), every node carries
//! its byte range with line/column, `<>…</>` is a
//! [`XmlNode::Fragment`] root, and mismatched or unclosed tags
//! are accepted with a `recovered` marker on the element. Text
//! nodes carry entity-decoded content; CDATA, comments, PIs, and
//! declarations carry their inner text verbatim.

pub mod iter;
pub mod node;

pub use iter::{Holes, HolesMut};
pub use node::{
    XmlAttr, XmlAttrValue, XmlDoc, XmlElement, XmlFragment, XmlName, XmlNode, XmlQName, XmlRange,
};
