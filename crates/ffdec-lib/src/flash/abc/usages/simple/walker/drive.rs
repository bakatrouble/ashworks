// SPDX-License-Identifier: LGPL-3.0-or-later
//! `walkABC` driver of `ABCWalker`
//! (ABCWalker.java:75-100; split of the `walker`
//! module for the layout limit).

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
            walker,
            abc,
            &mut handled_bodies,
            &mut handled_infos,
            i32::try_from(script.init_method).unwrap_or(-1),
            script_index,
            -1,
            -1,
            -1,
            WalkType::Script,
            true,
            &mut Vec::new(),
        );
        walk_traits(
            walker,
            abc,
            &script.traits,
            script_index,
            -1,
            -1,
            -1,
            -1,
            &mut handled_bodies,
            &mut handled_infos,
            &handled_classes,
            WalkType::Script,
            &mut Vec::new(),
        );
    }

    if walk_orphan_items {
        for method_pos in 0..abc.methods.len() {
            optional_handle_method_info(
                walker,
                abc,
                &mut handled_bodies,
                &mut handled_infos,
                i32::try_from(method_pos).unwrap_or(i32::MAX),
                -1,
                -1,
                -1,
                -1,
                WalkType::Orphan,
                false,
                &mut Vec::new(),
            );
        }
        for body_pos in 0..abc.bodies.len() {
            optional_handle_method_body(
                walker,
                abc,
                &mut handled_bodies,
                &mut handled_infos,
                i32::try_from(body_pos).unwrap_or(i32::MAX),
                -1,
                -1,
                -1,
                -1,
                WalkType::Orphan,
                false,
                &mut Vec::new(),
            );
        }
        for class_pos in 0..abc.instances.len() {
            optional_handle_class(
                walker,
                abc,
                &handled_classes,
                &mut handled_bodies,
                &mut handled_infos,
                i32::try_from(class_pos).unwrap_or(i32::MAX),
                -1,
                -1,
                -1,
                WalkType::Orphan,
            );
        }
    }
}
