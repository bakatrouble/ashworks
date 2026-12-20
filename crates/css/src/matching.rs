//! Selector matching on servo `selectors::matching`.
//!
//! [`FlexElement`] is a minimal component node (tag, namespace URI, id,
//! style-names, view states, parent chain). `selectors` 0.43 requires
//! `Element: Copy`, which an owned node full of `String`s cannot be, so
//! matching runs on [`FlexElementRef`], a `Copy` handle borrowing the node;
//! the handle's `Element` impl is the old one, method for method.
//! [`selector_matches`] runs the real matching engine; [`rule_matches`]
//! answers "does this style rule apply here", which is what `StyleModule`
//! needs when grouping declarations by subject.

use selectors::attr::{AttrSelectorOperation, CaseSensitivity, NamespaceConstraint};
use selectors::bloom::BloomFilter;
use selectors::context::{
    MatchingForInvalidation, MatchingMode, NeedsSelectorFlags, QuirksMode, SelectorCaches,
};
use selectors::matching::{ElementSelectorFlags, MatchingContext, matches_selector_list};
use selectors::parser::{Selector, SelectorList};
use selectors::{Element, OpaqueElement};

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

/// `Copy` borrowing handle to a [`FlexElement`]; the `Element` impl below
/// is the direct port of the old owned-node impl.
#[derive(Clone, Copy, Debug)]
struct FlexElementRef<'a>(&'a FlexElement);

impl Element for FlexElementRef<'_> {
    type Impl = FlexSelector;

    fn opaque(&self) -> OpaqueElement {
        OpaqueElement::new(self.0)
    }

    fn parent_element(&self) -> Option<Self> {
        self.0.parent.as_deref().map(Self)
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

    fn first_element_child(&self) -> Option<Self> {
        None // FlexElement models no children.
    }

    fn is_html_element_in_html_document(&self) -> bool {
        false
    }

    fn has_local_name(&self, local_name: &str) -> bool {
        self.0.tag == *local_name
    }

    /// Empty string = no namespace (matches Java's unresolved handling).
    fn has_namespace(&self, ns: &str) -> bool {
        self.0.namespace_uri == *ns
    }

    fn is_same_type(&self, other: &Self) -> bool {
        self.0.tag == other.0.tag && self.0.namespace_uri == other.0.namespace_uri
    }

    fn attr_matches(
        &self,
        _ns: &NamespaceConstraint<&FlexAtom>,
        _local_name: &FlexAtom,
        _operation: &AttrSelectorOperation<&FlexAtom>,
    ) -> bool {
        false // `[attr]` selectors are rejected at parse time.
    }

    fn match_non_ts_pseudo_class(
        &self,
        pc: &FlexPseudoClass,
        _context: &mut MatchingContext<FlexSelector>,
    ) -> bool {
        self.0.states.iter().any(|s| s == &pc.0)
    }

    fn match_pseudo_element(
        &self,
        _pe: &FlexPseudoElement,
        _context: &mut MatchingContext<FlexSelector>,
    ) -> bool {
        false
    }

    fn apply_selector_flags(&self, _flags: ElementSelectorFlags) {
        // Invalidation tracking only; Flex nodes are immutable snapshots.
    }

    fn is_link(&self) -> bool {
        false
    }

    fn is_html_slot_element(&self) -> bool {
        false
    }

    fn has_id(&self, id: &FlexAtom, _case_sensitivity: CaseSensitivity) -> bool {
        self.0.id.as_deref() == Some(id.0.as_str())
    }

    fn has_class(&self, name: &FlexAtom, _case_sensitivity: CaseSensitivity) -> bool {
        self.0.classes.iter().any(|c| c == &name.0)
    }

    fn has_custom_state(&self, _name: &FlexAtom) -> bool {
        false // `:state()` is a functional pseudo; never parsed.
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
        self.0.parent.is_none()
    }

    fn add_element_unique_hashes(&self, _filter: &mut BloomFilter) -> bool {
        // Nothing to add: `false` tells relative-selector filtering that no
        // filter was built, so it must not fast-reject (we never parse
        // `:has()` either).
        false
    }
}

/// Run `selectors::matching` for one compiled selector.
#[must_use]
pub fn selector_matches(element: &FlexElement, selector: &Selector<FlexSelector>) -> bool {
    let list = SelectorList::from_one(selector.clone());
    let mut caches = SelectorCaches::default();
    let mut context = MatchingContext::new(
        MatchingMode::Normal,
        None,
        &mut caches,
        QuirksMode::NoQuirks,
        NeedsSelectorFlags::No,
        MatchingForInvalidation::No,
    );
    matches_selector_list(&list, FlexElementRef(element), &mut context)
}

/// True if any selector of the rule matches the element.
#[must_use]
pub fn rule_matches(element: &FlexElement, rule: &StyleRule) -> bool {
    rule.selectors
        .iter()
        .filter_map(|s| s.parcel.as_ref())
        .any(|sel| selector_matches(element, sel))
}
