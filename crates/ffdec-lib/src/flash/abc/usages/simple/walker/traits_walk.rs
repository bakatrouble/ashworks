// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trait walk of `ABCWalker` (Java `walkTraits`,
//! ABCWalker.java:214-255; split of the `walker`
//! module for the layout limit).

use std::collections::HashSet;
use std::hash::BuildHasher;

use ash_abc_core::structured::{Abc, Trait};

use super::optional::{optional_handle_class, optional_handle_method_info};
use super::{AbcWalker, WalkType};

/// Trait walk (Java `walkTraits`, ABCWalker.java:214-255).
#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub fn walk_traits<S: BuildHasher + Clone>(
    walker: &mut dyn AbcWalker,
    abc: &Abc,
    traits: &[Trait],
    script_index: i32,
    script_trait_index: i32,
    class_index: i32,
    trait_index: i32,
    body_index: i32,
    handled_bodies: &mut HashSet<i32, S>,
    handled_infos: &mut HashSet<i32, S>,
    handled_classes: &HashSet<i32, S>,
    walk_type: WalkType,
    call_stack: &mut [i32],
) {
    let mut script_trait_index = script_trait_index;
    let mut trait_index = trait_index;
    let mut body_trait_index: i32 = -1;

    for (pos, trait_) in traits.iter().enumerate() {
        let i = i32::try_from(pos).unwrap_or(i32::MAX);
        if class_index == -1 {
            script_trait_index = i;
        }
        if body_index == -1 && class_index != -1 {
            trait_index = i;
        }
        if body_index != -1 {
            body_trait_index = i;
        }
        if trait_.has_metadata()
            && let Some(metadata) = &trait_.metadata
        {
            for (m_pos, md_index) in metadata.iter().enumerate() {
                walker.handle_metadata_info(
                    abc,
                    i32::try_from(*md_index).unwrap_or(-1),
                    trait_,
                    script_index,
                    script_trait_index,
                    class_index,
                    i,
                    i32::try_from(m_pos).unwrap_or(i32::MAX),
                    walk_type,
                );
            }
        }
        match trait_.tag() {
            4 => {
                walker.handle_trait_class(abc, trait_, script_index, i);
                optional_handle_class(
                    walker,
                    abc,
                    handled_classes,
                    handled_bodies,
                    handled_infos,
                    i32::try_from(trait_.type_or_target).unwrap_or(-1),
                    script_index,
                    script_trait_index,
                    i,
                    walk_type,
                );
            }
            1..=3 => {
                optional_handle_method_info(
                    walker,
                    abc,
                    handled_bodies,
                    handled_infos,
                    i32::try_from(trait_.method_info()).unwrap_or(-1),
                    script_index,
                    script_trait_index,
                    class_index,
                    i,
                    walk_type,
                    false,
                    &mut Vec::new(),
                );
                walker.handle_trait_method_getter_setter(
                    abc,
                    trait_,
                    script_index,
                    script_trait_index,
                    class_index,
                    i,
                    walk_type,
                );
            }
            5 => {
                optional_handle_method_info(
                    walker,
                    abc,
                    handled_bodies,
                    handled_infos,
                    i32::try_from(trait_.method_info()).unwrap_or(-1),
                    script_index,
                    script_trait_index,
                    class_index,
                    i,
                    walk_type,
                    false,
                    &mut Vec::new(),
                );
                walker.handle_trait_function(
                    abc,
                    trait_,
                    script_index,
                    script_trait_index,
                    class_index,
                    i,
                    walk_type,
                );
            }
            0 | 6 => {
                walker.handle_trait_slot_const(
                    abc,
                    trait_,
                    script_index,
                    script_trait_index,
                    class_index,
                    trait_index,
                    body_index,
                    body_trait_index,
                    walk_type,
                    call_stack,
                );
            }
            _ => {}
        }
    }
}
