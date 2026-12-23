// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trait walk of `ABCWalker` (Java `walkTraits`,
//! ABCWalker.java:214-255; split of the `walker`
//! module for the layout limit).

use crate::flash::abc::usages::simple::walker::optional::OptionalHandleMethodInfoArgs;
use crate::flash::abc::usages::simple::walker::optional::{
    OptionalHandleClassInputs, OptionalHandleClassOutputs,
};
use std::collections::HashSet;
use std::hash::BuildHasher;

use ash_abc_core::structured::{Abc, Trait};

use super::optional::{optional_handle_class, optional_handle_method_info};
use super::{
    AbcWalker, HandleMetadataInfoArgs, HandleTraitFunctionArgs, HandleTraitMethodGetterSetterArgs,
    HandleTraitSlotConstArgs, WalkType,
};

/// Arguments for [`walk_traits`].
pub struct WalkTraitsArgs<'a, S> {
    pub walker: &'a mut dyn AbcWalker,
    pub abc: &'a Abc,
    pub traits: &'a [Trait],
    pub script_index: i32,
    pub script_trait_index: i32,
    pub class_index: i32,
    pub trait_index: i32,
    pub body_index: i32,
    pub handled_bodies: &'a mut HashSet<i32, S>,
    pub handled_infos: &'a mut HashSet<i32, S>,
    pub handled_classes: &'a HashSet<i32, S>,
    pub walk_type: WalkType,
    pub call_stack: &'a mut [i32],
}

/// Trait walk (Java `walkTraits`, ABCWalker.java:214-255).
pub fn walk_traits<S: BuildHasher + Clone>(args: WalkTraitsArgs<S>) {
    let mut args = args;
    let traits = args.traits;
    let mut indices = TraitWalkIndices {
        script: args.script_trait_index,
        current: args.trait_index,
        body: -1,
    };
    for (pos, trait_) in traits.iter().enumerate() {
        walk_one_trait(&mut args, &mut indices, pos, trait_);
    }
}

/// Mutable index state of [`walk_traits`].
struct TraitWalkIndices {
    script: i32,
    current: i32,
    body: i32,
}

/// One trait of [`walk_traits`].
fn walk_one_trait<S: BuildHasher + Clone>(
    args: &mut WalkTraitsArgs<S>,
    indices: &mut TraitWalkIndices,
    pos: usize,
    trait_: &Trait,
) {
    let i = i32::try_from(pos).unwrap_or(i32::MAX);
    if args.class_index == -1 {
        indices.script = i;
    }
    if args.body_index == -1 && args.class_index != -1 {
        indices.current = i;
    }
    if args.body_index != -1 {
        indices.body = i;
    }
    walk_trait_metadata(args, indices, i, trait_);
    match trait_.tag() {
        4 => {
            args.walker
                .handle_trait_class(args.abc, trait_, args.script_index, i);
            let _ = optional_handle_class(
                &OptionalHandleClassInputs {
                    abc: args.abc,
                    handled_classes: args.handled_classes,
                    index: i32::try_from(trait_.type_or_target).unwrap_or(-1),
                    script_index: args.script_index,
                    script_trait_index: indices.script,
                    trait_index: i,
                    walk_type: args.walk_type,
                },
                &mut OptionalHandleClassOutputs {
                    walker: args.walker,
                    handled_bodies: args.handled_bodies,
                    handled_infos: args.handled_infos,
                },
            );
        }
        1..=3 => {
            optional_handle_method_info(OptionalHandleMethodInfoArgs {
                walker: args.walker,
                abc: args.abc,
                handled_bodies: args.handled_bodies,
                handled_infos: args.handled_infos,
                index: i32::try_from(trait_.method_info()).unwrap_or(-1),
                script_index: args.script_index,
                script_trait_index: indices.script,
                class_index: args.class_index,
                trait_index: i,
                walk_type: args.walk_type,
                initializer: false,
                call_stack: &mut Vec::new(),
            });
            args.walker
                .handle_trait_method_getter_setter(HandleTraitMethodGetterSetterArgs {
                    abc: args.abc,
                    trait_,
                    script_index: args.script_index,
                    script_trait_index: indices.script,
                    class_index: args.class_index,
                    trait_index: i,
                    walk_type: args.walk_type,
                });
        }
        5 => {
            optional_handle_method_info(OptionalHandleMethodInfoArgs {
                walker: args.walker,
                abc: args.abc,
                handled_bodies: args.handled_bodies,
                handled_infos: args.handled_infos,
                index: i32::try_from(trait_.method_info()).unwrap_or(-1),
                script_index: args.script_index,
                script_trait_index: indices.script,
                class_index: args.class_index,
                trait_index: i,
                walk_type: args.walk_type,
                initializer: false,
                call_stack: &mut Vec::new(),
            });
            args.walker.handle_trait_function(HandleTraitFunctionArgs {
                abc: args.abc,
                trait_,
                script_index: args.script_index,
                script_trait_index: indices.script,
                class_index: args.class_index,
                trait_index: i,
                walk_type: args.walk_type,
            });
        }
        0 | 6 => {
            args.walker
                .handle_trait_slot_const(HandleTraitSlotConstArgs {
                    abc: args.abc,
                    trait_,
                    script_index: args.script_index,
                    script_trait_index: indices.script,
                    class_index: args.class_index,
                    trait_index: indices.current,
                    body_index: args.body_index,
                    body_trait_index: indices.body,
                    walk_type: args.walk_type,
                    call_stack: args.call_stack,
                });
        }
        _ => {}
    }
}

/// Metadata walk of one trait in [`walk_one_trait`].
fn walk_trait_metadata<S: BuildHasher + Clone>(
    args: &mut WalkTraitsArgs<S>,
    indices: &TraitWalkIndices,
    i: i32,
    trait_: &Trait,
) {
    if trait_.has_metadata()
        && let Some(metadata) = &trait_.metadata
    {
        for (m_pos, md_index) in metadata.iter().enumerate() {
            args.walker.handle_metadata_info(HandleMetadataInfoArgs {
                abc: args.abc,
                index: i32::try_from(*md_index).unwrap_or(-1),
                trait_,
                script_index: args.script_index,
                script_trait_index: indices.script,
                class_index: args.class_index,
                trait_index: i,
                trait_metadata_index: i32::try_from(m_pos).unwrap_or(i32::MAX),
                walk_type: args.walk_type,
            });
        }
    }
}
