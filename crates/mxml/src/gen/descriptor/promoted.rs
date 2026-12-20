//! Promoted-sibling computation for descriptor children (extracted
//! from `children.rs` for the 400-line cap): a state-filtered visual
//! child's nearest preceding persistent sibling is force-declared
//! (`buildRelativeSiblingList`, StatesModel.java:702-742).

use std::collections::HashSet;

use crate::dom::Node;

use super::super::manifest::is_component_ns;
use super::super::{Codegen, FlatChild};

/// Indices (into `flat`) of persistent siblings promoted by a
/// following state-filtered sibling; empty for non-container
/// parents.
pub(super) fn promoted_siblings(
    codegen: &Codegen<'_>,
    flat: &[FlatChild<'_>],
    halo_container: bool,
) -> HashSet<usize> {
    // Child indices a filtered sibling's relative placement will
    // name: walk backwards to the first persistent sibling
    // (`buildRelativeSiblingList` stops there).
    let is_candidate = |child: &Node| {
        matches!(child, Node::Component { tag, .. }
            if !(Codegen::is_named_property(child)
                || is_component_ns(tag)
                    && tag.local.starts_with(|c: char| c.is_ascii_lowercase())))
    };
    let mut promoted: HashSet<usize> = HashSet::new();
    if halo_container {
        let candidates: Vec<usize> = flat
            .iter()
            .enumerate()
            .filter(|(_, fc)| is_candidate(fc.node))
            .map(|(i, _)| i)
            .collect();
        for (pos, &idx) in candidates.iter().enumerate() {
            let Node::Component {
                tag,
                attributes,
                children: kids,
            } = flat[idx].node
            else {
                continue;
            };
            if !codegen.is_state_filtered(tag, attributes, kids) {
                continue;
            }
            for &prev in candidates[..pos].iter().rev() {
                let Node::Component {
                    tag: ptag,
                    attributes: pattrs,
                    children: pkids,
                } = flat[prev].node
                else {
                    continue;
                };
                if !codegen.is_state_filtered(ptag, pattrs, pkids) {
                    promoted.insert(prev);
                    break;
                }
            }
        }
    }
    promoted
}
