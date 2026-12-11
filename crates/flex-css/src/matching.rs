//! Selector matching on `parcel_selectors::matching`.
//!
//! [`FlexElement`] is a minimal component node (tag, namespace URI, id,
//! style-names, view states, parent chain) implementing
//! `parcel_selectors::Element`. [`selector_matches`] runs the real matching
//! engine; [`rule_matches`] answers "does this style rule apply here", which
//! is what `StyleModule` needs when grouping declarations by subject.

use parcel_selectors::context::{MatchingMode, QuirksMode};
use parcel_selectors::matching::{matches_selector_list, MatchingContext};
use parcel_selectors::parser::{Selector, SelectorList};
use parcel_selectors::{attr::AttrSelectorOperation, attr::NamespaceConstraint};
use parcel_selectors::{Element, OpaqueElement};

use crate::model::StyleRule;
use crate::selector::{FlexAtom, FlexPseudoClass, FlexPseudoElement, FlexSelector};

/// A test/component node for matching: local tag name, namespace URI,
/// optional id, style-name classes, active view states, element parent.
#[derive(Clone, Debug, Default)]
pub struct FlexElement {
    pub tag: String,
    pub namespace_uri: String,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub states: Vec<String>,
    pub parent: Option<Box<FlexElement>>,
}

impl FlexElement {
    pub fn new(tag: impl Into<String>) -> Self {
        Self {
            tag: tag.into(),
            ..Default::default()
        }
    }

    #[must_use]
    pub fn with_namespace(mut self, uri: impl Into<String>) -> Self {
        self.namespace_uri = uri.into();
        self
    }

    #[must_use]
    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    #[must_use]
    pub fn with_classes(mut self, classes: &[&str]) -> Self {
        self.classes = classes
            .iter()
            .map(std::string::ToString::to_string)
            .collect();
        self
    }

    #[must_use]
    pub fn with_states(mut self, states: &[&str]) -> Self {
        self.states = states
            .iter()
            .map(std::string::ToString::to_string)
            .collect();
        self
    }

    #[must_use]
    pub fn with_parent(mut self, parent: FlexElement) -> Self {
        self.parent = Some(Box::new(parent));
        self
    }
}

impl<'i> Element<'i> for FlexElement {
    type Impl = FlexSelector;

    fn opaque(&self) -> OpaqueElement {
        OpaqueElement::new(self)
    }

    fn parent_element(&self) -> Option<Self> {
        self.parent.as_deref().cloned()
    }

    fn parent_node_is_shadow_root(&self) -> bool {
        false
    }

    fn containing_shadow_host(&self) -> Option<Self> {
        None
    }

    fn is_pseudo_element(&self) -> bool {
        false
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        None
    }

    fn next_sibling_element(&self) -> Option<Self> {
        None
    }

    fn is_html_element_in_html_document(&self) -> bool {
        false
    }

    fn has_local_name(&self, local_name: &str) -> bool {
        self.tag == *local_name
    }

    /// Empty string = no namespace (matches Java's unresolved handling).
    fn has_namespace(&self, ns: &str) -> bool {
        self.namespace_uri == *ns
    }

    fn is_same_type(&self, other: &Self) -> bool {
        self.tag == other.tag && self.namespace_uri == other.namespace_uri
    }

    fn attr_matches(
        &self,
        _ns: &NamespaceConstraint<&FlexAtom>,
        _local_name: &FlexAtom,
        _operation: &AttrSelectorOperation<&FlexAtom>,
    ) -> bool {
        false // `[attr]` selectors are rejected at parse time.
    }

    fn match_non_ts_pseudo_class<F>(
        &self,
        pc: &FlexPseudoClass,
        _context: &mut MatchingContext<'_, 'i, FlexSelector>,
        _flags_setter: &mut F,
    ) -> bool
    where
        F: FnMut(&Self, parcel_selectors::matching::ElementSelectorFlags),
    {
        self.states.iter().any(|s| s == &pc.0)
    }

    fn match_pseudo_element(
        &self,
        _pe: &FlexPseudoElement,
        _context: &mut MatchingContext<'_, 'i, FlexSelector>,
    ) -> bool {
        false
    }

    fn is_link(&self) -> bool {
        false
    }

    fn is_html_slot_element(&self) -> bool {
        false
    }

    fn has_id(
        &self,
        id: &FlexAtom,
        _case_sensitivity: parcel_selectors::attr::CaseSensitivity,
    ) -> bool {
        self.id.as_deref() == Some(id.0.as_str())
    }

    fn has_class(
        &self,
        name: &FlexAtom,
        _case_sensitivity: parcel_selectors::attr::CaseSensitivity,
    ) -> bool {
        self.classes.iter().any(|c| c == &name.0)
    }

    fn imported_part(&self, _name: &FlexAtom) -> Option<FlexAtom> {
        None
    }

    fn is_part(&self, _name: &FlexAtom) -> bool {
        false
    }

    fn is_empty(&self) -> bool {
        false
    }

    fn is_root(&self) -> bool {
        self.parent.is_none()
    }
}

/// Run `parcel_selectors::matching` for one compiled selector.
#[must_use]
pub fn selector_matches(element: &FlexElement, selector: &Selector<'static, FlexSelector>) -> bool {
    let list = SelectorList::from(selector.clone());
    let mut context = MatchingContext::new(MatchingMode::Normal, None, None, QuirksMode::NoQuirks);
    matches_selector_list(&list, element, &mut context)
}

/// True if any selector of the rule matches the element.
#[must_use]
pub fn rule_matches(element: &FlexElement, rule: &StyleRule) -> bool {
    rule.selectors
        .iter()
        .filter_map(|s| s.parcel.as_ref())
        .any(|sel| selector_matches(element, sel))
}
