// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trait walk of `ABCWalker` (Java `walkTraits`,
//! ABCWalker.java:214-255; split of the `walker`
//! module for the layout limit).

use crate::flash::abc::usages::simple::walker::optional::{
    OptionalHandleClassInputs, OptionalHandleClassOutputs,
};
use crate::flash::abc::usages::simple::walker::optional::{
    OptionalHandleMethodInfoInputs, OptionalHandleMethodInfoOutputs,
};
use std::collections::HashSet;
use std::hash::BuildHasher;

use ash_abc_core::structured::{Abc, Trait};

use super::optional::{optional_handle_class, optional_handle_method_info};
use super::{
    AbcWalker, HandleMetadataInfoInputs, HandleTraitFunctionInputs,
    HandleTraitMethodGetterSetterInputs, HandleTraitSlotConstInputs, WalkType,
};

/// Read-only inputs of [`walk_traits`].
pub struct WalkTraitsInputs<'a, S> {
    pub abc: &'a Abc,
    pub traits: &'a [Trait],
    pub script_index: i32,
    pub script_trait_index: i32,
    pub class_index: i32,
    pub trait_index: i32,
    pub body_index: i32,
    pub handled_classes: &'a HashSet<i32, S>,
}

/// Mutable outputs of [`walk_traits`].
pub struct WalkTraitsOutputs<'a, S> {
    pub walker: &'a mut dyn AbcWalker,
    pub handled_bodies: &'a mut HashSet<i32, S>,
    pub handled_infos: &'a mut HashSet<i32, S>,
    pub call_stack: &'a mut [i32],
}

/// Trait walk (Java `walkTraits`, ABCWalker.java:214-255).
pub fn walk_traits<S: BuildHasher + Clone>(
    walk_type: WalkType,
    inputs: &WalkTraitsInputs<'_, S>,
    outputs: &mut WalkTraitsOutputs<'_, S>,
) {
    let traits = inputs.traits;
    let mut indices = TraitWalkIndices {
        script: inputs.script_trait_index,
        current: inputs.trait_index,
        body: -1,
    };
    for (pos, trait_) in traits.iter().enumerate() {
        walk_one_trait(walk_type, inputs, outputs, &mut indices, pos, trait_);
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
    walk_type: WalkType,
    inputs: &WalkTraitsInputs<'_, S>,
    outputs: &mut WalkTraitsOutputs<'_, S>,
    indices: &mut TraitWalkIndices,
    pos: usize,
    trait_: &Trait,
) {
    let i = i32::try_from(pos).unwrap_or(i32::MAX);
    if inputs.class_index == -1 {
        indices.script = i;
    }
    if inputs.body_index == -1 && inputs.class_index != -1 {
        indices.current = i;
    }
    if inputs.body_index != -1 {
        indices.body = i;
    }
    walk_trait_metadata(walk_type, inputs, outputs, indices, i, trait_);
    match trait_.tag() {
        4 => {
            outputs
                .walker
                .handle_trait_class(inputs.abc, trait_, inputs.script_index, i);
            let _ = optional_handle_class(
                &OptionalHandleClassInputs {
                    abc: inputs.abc,
                    handled_classes: inputs.handled_classes,
                    index: i32::try_from(trait_.type_or_target).unwrap_or(-1),
                    script_index: inputs.script_index,
                    script_trait_index: indices.script,
                    trait_index: i,
                    walk_type,
                },
                &mut OptionalHandleClassOutputs {
                    walker: outputs.walker,
                    handled_bodies: outputs.handled_bodies,
                    handled_infos: outputs.handled_infos,
                },
            );
        }
        1..=3 => walk_one_trait_method(walk_type, inputs, outputs, indices, i, trait_),
        5 => {
            optional_handle_method_info(
                &OptionalHandleMethodInfoInputs {
                    abc: inputs.abc,
                    index: i32::try_from(trait_.method_info()).unwrap_or(-1),
                    script_index: inputs.script_index,
                    script_trait_index: indices.script,
                    class_index: inputs.class_index,
                    trait_index: i,
                    walk_type,
                    initializer: false,
                },
                &mut OptionalHandleMethodInfoOutputs {
                    walker: outputs.walker,
                    handled_bodies: outputs.handled_bodies,
                    handled_infos: outputs.handled_infos,
                    call_stack: &mut Vec::new(),
                },
            );
            outputs
                .walker
                .handle_trait_function(HandleTraitFunctionInputs {
                    abc: inputs.abc,
                    trait_,
                    script_index: inputs.script_index,
                    script_trait_index: indices.script,
                    class_index: inputs.class_index,
                    trait_index: i,
                    walk_type,
                });
        }
        0 | 6 => {
            outputs.walker.handle_trait_slot_const(
                walk_type,
                outputs.call_stack,
                &HandleTraitSlotConstInputs {
                    abc: inputs.abc,
                    trait_,
                    script_index: inputs.script_index,
                    script_trait_index: indices.script,
                    class_index: inputs.class_index,
                    trait_index: indices.current,
                    body_index: inputs.body_index,
                    body_trait_index: indices.body,
                },
            );
        }
        _ => {}
    }
}

/// Method/getter/setter arm of [`walk_one_trait`].
fn walk_one_trait_method<S: BuildHasher + Clone>(
    walk_type: WalkType,
    inputs: &WalkTraitsInputs<'_, S>,
    outputs: &mut WalkTraitsOutputs<'_, S>,
    indices: &TraitWalkIndices,
    i: i32,
    trait_: &Trait,
) {
    optional_handle_method_info(
        &OptionalHandleMethodInfoInputs {
            abc: inputs.abc,
            index: i32::try_from(trait_.method_info()).unwrap_or(-1),
            script_index: inputs.script_index,
            script_trait_index: indices.script,
            class_index: inputs.class_index,
            trait_index: i,
            walk_type,
            initializer: false,
        },
        &mut OptionalHandleMethodInfoOutputs {
            walker: outputs.walker,
            handled_bodies: outputs.handled_bodies,
            handled_infos: outputs.handled_infos,
            call_stack: &mut Vec::new(),
        },
    );
    outputs
        .walker
        .handle_trait_method_getter_setter(HandleTraitMethodGetterSetterInputs {
            abc: inputs.abc,
            trait_,
            script_index: inputs.script_index,
            script_trait_index: indices.script,
            class_index: inputs.class_index,
            trait_index: i,
            walk_type,
        });
}

/// Metadata walk of one trait in [`walk_one_trait`].
fn walk_trait_metadata<S: BuildHasher + Clone>(
    walk_type: WalkType,
    inputs: &WalkTraitsInputs<'_, S>,
    outputs: &mut WalkTraitsOutputs<'_, S>,
    indices: &TraitWalkIndices,
    i: i32,
    trait_: &Trait,
) {
    if trait_.has_metadata()
        && let Some(metadata) = &trait_.metadata
    {
        for md_index in metadata.as_slice() {
            outputs
                .walker
                .handle_metadata_info(&HandleMetadataInfoInputs {
                    abc: inputs.abc,
                    index: i32::try_from(*md_index).unwrap_or(-1),
                    script_index: inputs.script_index,
                    script_trait_index: indices.script,
                    trait_index: i,
                    walk_type,
                });
        }
    }
}
