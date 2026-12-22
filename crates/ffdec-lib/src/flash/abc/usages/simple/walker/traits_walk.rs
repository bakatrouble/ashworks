// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trait walk of `ABCWalker` (Java `walkTraits`,
//! ABCWalker.java:214-255; split of the `walker`
//! module for the layout limit).

use crate::flash::abc::usages::simple::walker::optional::OptionalHandleClassArgs;
use crate::flash::abc::usages::simple::walker::optional::OptionalHandleMethodInfoArgs;
use std::collections::HashSet;
use std::hash::BuildHasher;

use ash_abc_core::structured::{Abc, Trait};

use super::optional::{optional_handle_class, optional_handle_method_info};
use super::{
    AbcWalker, HandleMetadataInfoArgs, HandleTraitFunctionArgs, HandleTraitMethodGetterSetterArgs,
    HandleTraitSlotConstArgs, WalkType,
};

/// Arguments for [`walk_traits`].
pub struct WalkTraitsArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, S> {
    pub walker: &'a1 mut dyn AbcWalker,
    pub abc: &'a2 Abc,
    pub traits: &'a3 [Trait],
    pub script_index: i32,
    pub script_trait_index: i32,
    pub class_index: i32,
    pub trait_index: i32,
    pub body_index: i32,
    pub handled_bodies: &'a4 mut HashSet<i32, S>,
    pub handled_infos: &'a5 mut HashSet<i32, S>,
    pub handled_classes: &'a6 HashSet<i32, S>,
    pub walk_type: WalkType,
    pub call_stack: &'a7 mut [i32],
}

/// Trait walk (Java `walkTraits`, ABCWalker.java:214-255).
#[expect(
    clippy::too_many_lines,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub fn walk_traits<S: BuildHasher + Clone>(args: WalkTraitsArgs<'_, '_, '_, '_, '_, '_, '_, S>) {
    let WalkTraitsArgs {
        walker,
        abc,
        traits,
        script_index,
        script_trait_index,
        class_index,
        trait_index,
        body_index,
        handled_bodies,
        handled_infos,
        handled_classes,
        walk_type,
        call_stack,
    } = args;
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
                walker.handle_metadata_info(HandleMetadataInfoArgs {
                    abc,
                    index: i32::try_from(*md_index).unwrap_or(-1),
                    trait_,
                    script_index,
                    script_trait_index,
                    class_index,
                    trait_index: i,
                    trait_metadata_index: i32::try_from(m_pos).unwrap_or(i32::MAX),
                    walk_type,
                });
            }
        }
        match trait_.tag() {
            4 => {
                walker.handle_trait_class(abc, trait_, script_index, i);
                let _ = optional_handle_class(OptionalHandleClassArgs {
                    walker,
                    abc,
                    handled_classes,
                    handled_bodies,
                    handled_infos,
                    index: i32::try_from(trait_.type_or_target).unwrap_or(-1),
                    script_index,
                    script_trait_index,
                    trait_index: i,
                    walk_type,
                });
            }
            1..=3 => {
                optional_handle_method_info(OptionalHandleMethodInfoArgs {
                    walker,
                    abc,
                    handled_bodies,
                    handled_infos,
                    index: i32::try_from(trait_.method_info()).unwrap_or(-1),
                    script_index,
                    script_trait_index,
                    class_index,
                    trait_index: i,
                    walk_type,
                    initializer: false,
                    call_stack: &mut Vec::new(),
                });
                walker.handle_trait_method_getter_setter(HandleTraitMethodGetterSetterArgs {
                    abc,
                    trait_,
                    script_index,
                    script_trait_index,
                    class_index,
                    trait_index: i,
                    walk_type,
                });
            }
            5 => {
                optional_handle_method_info(OptionalHandleMethodInfoArgs {
                    walker,
                    abc,
                    handled_bodies,
                    handled_infos,
                    index: i32::try_from(trait_.method_info()).unwrap_or(-1),
                    script_index,
                    script_trait_index,
                    class_index,
                    trait_index: i,
                    walk_type,
                    initializer: false,
                    call_stack: &mut Vec::new(),
                });
                walker.handle_trait_function(HandleTraitFunctionArgs {
                    abc,
                    trait_,
                    script_index,
                    script_trait_index,
                    class_index,
                    trait_index: i,
                    walk_type,
                });
            }
            0 | 6 => {
                walker.handle_trait_slot_const(HandleTraitSlotConstArgs {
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
                });
            }
            _ => {}
        }
    }
}
