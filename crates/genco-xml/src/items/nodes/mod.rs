//! XML item modules.

pub(crate) mod text_item;
pub use text_item::Text;

pub(crate) mod node_item;
pub use node_item::{Node, Part};

pub(crate) mod interpolated_item;
pub use interpolated_item::{Interpolated, OwnedPart};

pub(crate) mod element_item;
pub use element_item::{Attribute, Element, OwnedAttribute};

pub(crate) mod empty_element_item;
pub use empty_element_item::EmptyElement;
