// SPDX-License-Identifier: LGPL-3.0-or-later
//! `walkABC` driver of `ABCWalker`
//! (ABCWalker.java:75-100; split of the `walker`
//! module for the layout limit).

use crate::flash::abc::usages::simple::walker::optional::{
    OptionalHandleClassInputs, OptionalHandleClassOutputs,
};
use crate::flash::abc::usages::simple::walker::optional::{
    OptionalHandleMethodBodyInputs, OptionalHandleMethodBodyOutputs,
};
use crate::flash::abc::usages::simple::walker::optional::{
    OptionalHandleMethodInfoInputs, OptionalHandleMethodInfoOutputs,
};
use crate::flash::abc::usages::simple::walker::traits_walk::{WalkTraitsInputs, WalkTraitsOutputs};
use std::collections::HashSet;

use ash_abc_core::structured::Abc;

use super::optional::{
    optional_handle_class, optional_handle_method_body, optional_handle_method_info,
};
use super::traits_walk::walk_traits;
use super::{AbcWalker, WalkType};

/// Walks an ABC (Java `walkABC`, ABCWalker.java:75-100).
pub fn walk_abc(walker: &mut dyn AbcWalker, abc: &Abc, walk_orphan_items: bool) {
    let handled_classes: HashSet<i32> = HashSet::new();
    let mut handled_infos: HashSet<i32> = HashSet::new();
    let mut handled_bodies: HashSet<i32> = HashSet::new();

    for (script_pos, script) in abc.scripts.iter().enumerate() {
        let script_index = i32::try_from(script_pos).unwrap_or(i32::MAX);
        walker.handle_script(abc, script_index);
        optional_handle_method_info(
            &OptionalHandleMethodInfoInputs {
                abc,
                index: i32::try_from(script.init_method).unwrap_or(-1),
                script_index,
                script_trait_index: -1,
                class_index: -1,
                trait_index: -1,
                walk_type: WalkType::Script,
                initializer: true,
            },
            &mut OptionalHandleMethodInfoOutputs {
                walker,
                handled_bodies: &mut handled_bodies,
                handled_infos: &mut handled_infos,
                call_stack: &mut Vec::new(),
            },
        );
        walk_traits(
            WalkType::Script,
            &WalkTraitsInputs {
                abc,
                traits: &script.traits,
                script_index,
                script_trait_index: -1,
                class_index: -1,
                trait_index: -1,
                body_index: -1,
                handled_classes: &handled_classes,
            },
            &mut WalkTraitsOutputs {
                walker,
                handled_bodies: &mut handled_bodies,
                handled_infos: &mut handled_infos,
                call_stack: &mut Vec::new(),
            },
        );
    }

    if walk_orphan_items {
        walk_orphans(
            walker,
            abc,
            &handled_classes,
            &mut handled_bodies,
            &mut handled_infos,
        );
    }
}

/// Orphan method/body/class walk of [`walk_abc`].
fn walk_orphans(
    walker: &mut dyn AbcWalker,
    abc: &Abc,
    handled_classes: &HashSet<i32>,
    handled_bodies: &mut HashSet<i32>,
    handled_infos: &mut HashSet<i32>,
) {
    for method_pos in 0..abc.methods.len() {
        optional_handle_method_info(
            &OptionalHandleMethodInfoInputs {
                abc,
                index: i32::try_from(method_pos).unwrap_or(i32::MAX),
                script_index: -1,
                script_trait_index: -1,
                class_index: -1,
                trait_index: -1,
                walk_type: WalkType::Orphan,
                initializer: false,
            },
            &mut OptionalHandleMethodInfoOutputs {
                walker,
                handled_bodies: &mut *handled_bodies,
                handled_infos: &mut *handled_infos,
                call_stack: &mut Vec::new(),
            },
        );
    }
    for body_pos in 0..abc.bodies.len() {
        optional_handle_method_body(
            &OptionalHandleMethodBodyInputs {
                abc,
                index: i32::try_from(body_pos).unwrap_or(i32::MAX),
                script_index: -1,
                script_trait_index: -1,
                class_index: -1,
                trait_index: -1,
                walk_type: WalkType::Orphan,
                initializer: false,
            },
            &mut OptionalHandleMethodBodyOutputs {
                walker,
                handled_bodies: &mut *handled_bodies,
                handled_infos: &mut *handled_infos,
                call_stack: &mut Vec::new(),
            },
        );
    }
    for class_pos in 0..abc.instances.len() {
        let _ = optional_handle_class(
            &OptionalHandleClassInputs {
                abc,
                handled_classes,
                index: i32::try_from(class_pos).unwrap_or(i32::MAX),
                script_index: -1,
                script_trait_index: -1,
                trait_index: -1,
                walk_type: WalkType::Orphan,
            },
            &mut OptionalHandleClassOutputs {
                walker,
                handled_bodies: &mut *handled_bodies,
                handled_infos: &mut *handled_infos,
            },
        );
    }
}
