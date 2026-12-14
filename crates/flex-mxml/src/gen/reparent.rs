//! `fx:Reparent` handling: deferred `AddItems` construction.
//!
//! Java queues reparent nodes instead of registering them inline
//! (`StatesModel.registerStateSpecificNode`,
//! StatesModel.java:186-193,368-377) and resolves them only after the
//! document is built (`MxmlDocument.postProcessStates` →
//! `StatesModel.processReparents`, MxmlDocument.java:956-964,
//! StatesModel.java:653-681), when the target model exists by id
//! (`processReparentNode`, StatesModel.java:275-342). A reparent
//! model never appears in the destination's content array
//! (`Array.getElementInitializerIterator` filters reparent entries,
//! Array.java:113-122); the walks below therefore skip the item and
//! queue the override instead. A reparent without
//! `includeIn`/`excludeFrom` is not state-specific at all
//! (`AbstractBuilder.processStateAttributes`,
//! AbstractBuilder.java:440-506) and contributes nothing.

use std::collections::BTreeMap;

use crate::dom::Attribute;

use super::exprs::attr_value;
use super::manifest::is_state_filter;
use super::scope::target_states;
use super::values::parse_string_list;
use super::{Codegen, ContentSibling, StateSpecific};

/// One queued `fx:Reparent` (`StatesModel.ReparentInfo`,
/// StatesModel.java:1613-1630): target id, the reparent's own state
/// filter, and the destination context snapshot at queue time.
#[derive(Debug, Clone)]
struct PendingReparent {
    target: String,
    includes: Vec<String>,
    excludes: Vec<String>,
    destination: Option<String>,
    property_name: Option<String>,
    preceding: Vec<ContentSibling>,
    is_style: bool,
}

/// Deferred reparent state: queued nodes plus the creator function
/// behind each explicit `id` (`processReparents` resolves targets
/// through the document declaration map, StatesModel.java:663-668).
#[derive(Debug, Default)]
pub(crate) struct ReparentState {
    pending: Vec<PendingReparent>,
    factories: BTreeMap<String, (String, String)>,
}

impl Codegen<'_> {
    /// Expanded states a filtered element's attributes add it in
    /// (`consolidateStateNames`, StatesModel.java:582-586); recorded
    /// on preceding-sibling entries for the relative-placement walk.
    pub(crate) fn sibling_states(&self, attributes: &[Attribute]) -> Vec<String> {
        let includes =
            attr_value(attributes, "includeIn").map_or_default(|v| parse_string_list(Some(&v)));
        let excludes =
            attr_value(attributes, "excludeFrom").map_or_default(|v| parse_string_list(Some(&v)));
        target_states(&self.state_names, &self.state_groups, &includes, &excludes)
    }

    /// Record an id'd component's creator function (`_Class_TagN_i`
    /// minus its suffix) so a later `processReparents` pass can name
    /// the target's items factory. Called from `support_component`.
    pub(crate) fn record_factory(&mut self, id: &str, func: &str) {
        let symbol = func
            .strip_suffix("_i")
            .or_else(|| func.strip_suffix("_c"))
            .unwrap_or(func)
            .to_string();
        self.reparents
            .factories
            .insert(id.to_string(), (symbol, func.to_string()));
    }

    /// Queue one `fx:Reparent` child (`queueReparent`,
    /// StatesModel.java:368-377). The caller has already kept the
    /// node out of the destination's content array. Without a state
    /// filter the node is not state-specific and nothing is queued.
    #[allow(
        clippy::too_many_arguments,
        reason = "threads the AddItems destination context beside the reparent node"
    )]
    pub(crate) fn queue_reparent(
        &mut self,
        attributes: &[Attribute],
        line: u32,
        destination: Option<String>,
        property_name: Option<String>,
        preceding: &[ContentSibling],
        is_style: bool,
    ) {
        if !self.is_2006 {
            self.validation_errors
                .extend(super::builder_state::state_attr_errors(
                    attributes,
                    line,
                    &self.state_names,
                    &self.state_groups,
                    true,
                ));
        }
        if !attributes.iter().any(|a| is_state_filter(&a.name)) {
            return;
        }
        let Some(target) = attr_value(attributes, "target") else {
            return;
        };
        if target.is_empty() {
            return;
        }
        let includes =
            attr_value(attributes, "includeIn").map_or_default(|v| parse_string_list(Some(&v)));
        let excludes =
            attr_value(attributes, "excludeFrom").map_or_default(|v| parse_string_list(Some(&v)));
        self.reparents.pending.push(PendingReparent {
            target,
            includes,
            excludes,
            destination,
            property_name,
            preceding: preceding.to_vec(),
            is_style,
        });
    }

    /// `processReparents` (StatesModel.java:653-681): resolve every
    /// queued reparent against the finished document and append its
    /// `AddItems` registration. Relative placement walks the
    /// destination's preceding siblings backwards
    /// (`buildRelativeSiblingList`, StatesModel.java:702-742): a
    /// persistent sibling terminates the walk, state-specific
    /// siblings join the relative list only when they share a state
    /// with the target model (`hasState`). Targets with no recorded
    /// creator function (descriptor-path components) are skipped,
    /// keeping the previous no-op emission for them.
    pub(crate) fn process_reparents(&mut self) {
        let pending = std::mem::take(&mut self.reparents.pending);
        for node in pending {
            let Some((symbol, func)) = self.reparents.factories.get(&node.target).cloned() else {
                continue;
            };
            let target_states = self
                .state_specifics
                .iter()
                .find(|s| s.symbol == symbol)
                .map_or_else(Vec::new, |s| {
                    s.targets(&self.state_names, &self.state_groups)
                });
            let mut relative_to: Vec<String> = Vec::new();
            for sibling in node.preceding.iter().rev() {
                if !sibling.state_specific {
                    if !sibling.id.is_empty() {
                        relative_to.push(sibling.id.clone());
                    }
                    break;
                }
                if !sibling.id.is_empty()
                    && sibling.states.iter().any(|s| target_states.contains(s))
                {
                    relative_to.push(sibling.id.clone());
                }
            }
            let position = if relative_to.is_empty() {
                "first".to_string()
            } else {
                "after".to_string()
            };
            self.state_specifics.push(StateSpecific {
                symbol,
                func,
                includes: node.includes,
                excludes: node.excludes,
                destination: node.destination,
                property_name: node.property_name,
                position,
                relative_to,
                transient: false,
                early_init: false,
                is_style: node.is_style,
            });
        }
    }
}
