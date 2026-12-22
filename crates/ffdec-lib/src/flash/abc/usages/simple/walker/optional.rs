// SPDX-License-Identifier: LGPL-3.0-or-later
//! Optional handlers of `ABCWalker`
//! (ABCWalker.java:116-196; split of the `walker`
//! module for the layout limit).

use std::collections::HashSet;
use std::hash::BuildHasher;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::generated::definition_table::DAT_METHOD_INDEX;

use super::find_body_index;
use super::traits_walk::walk_traits;
use super::{AbcWalker, WalkType};

/// Optional class handling (Java `optionalHandleClass`,
/// ABCWalker.java:116-128; the handled set is never
/// inserted into upstream — see `walker` module doc).
#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub fn optional_handle_class<S: BuildHasher + Clone>(
    walker: &mut dyn AbcWalker,
    abc: &Abc,
    handled_classes: &HashSet<i32, S>,
    handled_bodies: &mut HashSet<i32, S>,
    handled_infos: &mut HashSet<i32, S>,
    index: i32,
    script_index: i32,
    script_trait_index: i32,
    trait_index: i32,
    walk_type: WalkType,
) -> bool {
    if handled_classes.contains(&index) {
        return false;
    }
    walker.handle_class(abc, index, script_index, trait_index, walk_type);
    let Some(instance) = usize::try_from(index)
        .ok()
        .and_then(|pos| abc.instances.get(pos))
    else {
        return true;
    };
    let Some(class) = usize::try_from(index)
        .ok()
        .and_then(|pos| abc.classes.get(pos))
    else {
        return true;
    };
    optional_handle_method_info(
        walker,
        abc,
        handled_bodies,
        handled_infos,
        i32::try_from(instance.init_method).unwrap_or(-1),
        script_index,
        script_trait_index,
        index,
        -1,
        WalkType::Instance,
        true,
        &mut Vec::new(),
    );
    walk_traits(
        walker,
        abc,
        &instance.traits,
        script_index,
        script_trait_index,
        index,
        -1,
        -1,
        handled_bodies,
        handled_infos,
        handled_classes,
        WalkType::Instance,
        &mut Vec::new(),
    );
    optional_handle_method_info(
        walker,
        abc,
        handled_bodies,
        handled_infos,
        i32::try_from(class.init_method).unwrap_or(-1),
        script_index,
        script_trait_index,
        index,
        -1,
        WalkType::Class,
        true,
        &mut Vec::new(),
    );
    walk_traits(
        walker,
        abc,
        &class.traits,
        script_index,
        script_trait_index,
        index,
        -1,
        -1,
        handled_bodies,
        handled_infos,
        handled_classes,
        WalkType::Class,
        &mut Vec::new(),
    );
    true
}

/// Optional method-info handling (Java
/// `optionalHandleMethodInfo`, ABCWalker.java:145-164).
#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub fn optional_handle_method_info<S: BuildHasher + Clone>(
    walker: &mut dyn AbcWalker,
    abc: &Abc,
    handled_bodies: &mut HashSet<i32, S>,
    handled_infos: &mut HashSet<i32, S>,
    index: i32,
    script_index: i32,
    script_trait_index: i32,
    class_index: i32,
    trait_index: i32,
    walk_type: WalkType,
    initializer: bool,
    call_stack: &mut Vec<i32>,
) {
    if handled_infos.contains(&index) {
        return;
    }
    handled_infos.insert(index);
    if call_stack.contains(&index) {
        return;
    }
    call_stack.push(index);
    walker.handle_method_info(
        abc,
        index,
        script_index,
        script_trait_index,
        class_index,
        trait_index,
        walk_type,
        initializer,
        call_stack,
    );
    let body_index = find_body_index(abc, index);
    if body_index > -1 {
        optional_handle_method_body(
            walker,
            abc,
            handled_bodies,
            handled_infos,
            body_index,
            script_index,
            script_trait_index,
            class_index,
            trait_index,
            walk_type,
            initializer,
            call_stack,
        );
    }
    call_stack.pop();
}

/// Optional method-body handling (Java
/// `optionalHandleMethodBody`, ABCWalker.java:181-196;
/// the handled-classes argument quirk at line 195 is
/// ported as a snapshot clone of the infos set — the
/// classes set is never inserted into upstream, so this
/// differs only for a body-trait class whose index
/// enters the infos set during the same body-trait
/// walk; documented deviation).
#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub fn optional_handle_method_body<S: BuildHasher + Clone>(
    walker: &mut dyn AbcWalker,
    abc: &Abc,
    handled_bodies: &mut HashSet<i32, S>,
    handled_infos: &mut HashSet<i32, S>,
    index: i32,
    script_index: i32,
    script_trait_index: i32,
    class_index: i32,
    trait_index: i32,
    walk_type: WalkType,
    initializer: bool,
    call_stack: &mut Vec<i32>,
) {
    if handled_bodies.contains(&index) {
        return;
    }
    handled_bodies.insert(index);
    walker.handle_method_body(
        abc,
        index,
        script_index,
        class_index,
        trait_index,
        walk_type,
        initializer,
    );
    let Some(body) = usize::try_from(index)
        .ok()
        .and_then(|pos| abc.bodies.get(pos))
    else {
        return;
    };
    let decoded = Avm2Code::from_code_bytes(&body.code, Some(body));
    for ins in &decoded.code {
        for (operand_pos, operand_kind) in ins.definition.operands.iter().enumerate() {
            if *operand_kind == DAT_METHOD_INDEX {
                let operand = ins.operands.get(operand_pos).copied().unwrap_or(0);
                optional_handle_method_info(
                    walker,
                    abc,
                    handled_bodies,
                    handled_infos,
                    operand,
                    script_index,
                    script_trait_index,
                    class_index,
                    trait_index,
                    walk_type,
                    initializer,
                    call_stack,
                );
            }
        }
    }
    // Java ABCWalker.java:195 passes handledMethodInfos
    // where handledClasses belongs (see doc above).
    let infos_as_classes = handled_infos.clone();
    walk_traits(
        walker,
        abc,
        &body.traits,
        script_index,
        script_trait_index,
        class_index,
        trait_index,
        index,
        handled_bodies,
        handled_infos,
        &infos_as_classes,
        walk_type,
        call_stack,
    );
}
