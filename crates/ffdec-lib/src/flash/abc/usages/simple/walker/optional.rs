// SPDX-License-Identifier: LGPL-3.0-or-later
//! Optional handlers of `ABCWalker`
//! (ABCWalker.java:116-196; split of the `walker`
//! module for the layout limit).

use crate::flash::abc::usages::simple::walker::traits_walk::{WalkTraitsInputs, WalkTraitsOutputs};
use std::collections::HashSet;
use std::hash::BuildHasher;

use ash_abc_core::structured::{Abc, Class, Instance};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::generated::definition_table::DAT_METHOD_INDEX;

use super::find_body_index;
use super::traits_walk::walk_traits;
use super::{AbcWalker, HandleMethodBodyInputs, HandleMethodInfoInputs, WalkType};

/// Read-only inputs of [`optional_handle_class`].
pub struct OptionalHandleClassInputs<'a, S> {
    pub abc: &'a Abc,
    pub handled_classes: &'a HashSet<i32, S>,
    pub index: i32,
    pub script_index: i32,
    pub script_trait_index: i32,
    pub trait_index: i32,
    pub walk_type: WalkType,
}

/// Mutable outputs of [`optional_handle_class`].
pub struct OptionalHandleClassOutputs<'a, S> {
    pub walker: &'a mut dyn AbcWalker,
    pub handled_bodies: &'a mut HashSet<i32, S>,
    pub handled_infos: &'a mut HashSet<i32, S>,
}

/// Optional class handling (Java `optionalHandleClass`,
/// ABCWalker.java:116-128; the handled set is never
/// inserted into upstream — see `walker` module doc).
#[must_use]
pub fn optional_handle_class<S: BuildHasher + Clone>(
    inputs: &OptionalHandleClassInputs<'_, S>,
    outputs: &mut OptionalHandleClassOutputs<'_, S>,
) -> bool {
    let abc = inputs.abc;
    let handled_classes = inputs.handled_classes;
    let index = inputs.index;
    let script_index = inputs.script_index;
    let trait_index = inputs.trait_index;
    let walk_type = inputs.walk_type;
    let walker = &mut *outputs.walker;
    let handled_bodies = &mut *outputs.handled_bodies;
    let handled_infos = &mut *outputs.handled_infos;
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
    handle_class_traits(
        inputs,
        instance,
        class,
        walker,
        handled_bodies,
        handled_infos,
    );
    true
}

/// Instance/class trait walks of
/// [`optional_handle_class`].
fn handle_class_traits<S: BuildHasher + Clone>(
    inputs: &OptionalHandleClassInputs<'_, S>,
    instance: &Instance,
    class: &Class,
    walker: &mut dyn AbcWalker,
    handled_bodies: &mut HashSet<i32, S>,
    handled_infos: &mut HashSet<i32, S>,
) {
    let abc = inputs.abc;
    let handled_classes = inputs.handled_classes;
    let index = inputs.index;
    let script_index = inputs.script_index;
    let script_trait_index = inputs.script_trait_index;
    optional_handle_method_info(
        &OptionalHandleMethodInfoInputs {
            abc,
            index: i32::try_from(instance.init_method).unwrap_or(-1),
            script_index,
            script_trait_index,
            class_index: index,
            trait_index: -1,
            walk_type: WalkType::Instance,
            initializer: true,
        },
        &mut OptionalHandleMethodInfoOutputs {
            walker: &mut *walker,
            handled_bodies: &mut *handled_bodies,
            handled_infos: &mut *handled_infos,
            call_stack: &mut Vec::new(),
        },
    );
    walk_traits(
        WalkType::Instance,
        &WalkTraitsInputs {
            abc,
            traits: &instance.traits,
            script_index,
            script_trait_index,
            class_index: index,
            trait_index: -1,
            body_index: -1,
            handled_classes,
        },
        &mut WalkTraitsOutputs {
            walker: &mut *walker,
            handled_bodies: &mut *handled_bodies,
            handled_infos: &mut *handled_infos,
            call_stack: &mut Vec::new(),
        },
    );
    optional_handle_method_info(
        &OptionalHandleMethodInfoInputs {
            abc,
            index: i32::try_from(class.init_method).unwrap_or(-1),
            script_index,
            script_trait_index,
            class_index: index,
            trait_index: -1,
            walk_type: WalkType::Class,
            initializer: true,
        },
        &mut OptionalHandleMethodInfoOutputs {
            walker: &mut *walker,
            handled_bodies: &mut *handled_bodies,
            handled_infos: &mut *handled_infos,
            call_stack: &mut Vec::new(),
        },
    );
    walk_traits(
        WalkType::Class,
        &WalkTraitsInputs {
            abc,
            traits: &class.traits,
            script_index,
            script_trait_index,
            class_index: index,
            trait_index: -1,
            body_index: -1,
            handled_classes,
        },
        &mut WalkTraitsOutputs {
            walker: &mut *walker,
            handled_bodies: &mut *handled_bodies,
            handled_infos: &mut *handled_infos,
            call_stack: &mut Vec::new(),
        },
    );
}

/// Read-only inputs of [`optional_handle_method_info`].
pub struct OptionalHandleMethodInfoInputs<'a> {
    pub abc: &'a Abc,
    pub index: i32,
    pub script_index: i32,
    pub script_trait_index: i32,
    pub class_index: i32,
    pub trait_index: i32,
    pub walk_type: WalkType,
    pub initializer: bool,
}

/// Mutable outputs of [`optional_handle_method_info`].
pub struct OptionalHandleMethodInfoOutputs<'a, S> {
    pub walker: &'a mut dyn AbcWalker,
    pub handled_bodies: &'a mut HashSet<i32, S>,
    pub handled_infos: &'a mut HashSet<i32, S>,
    pub call_stack: &'a mut Vec<i32>,
}

/// Optional method-info handling (Java
/// `optionalHandleMethodInfo`, ABCWalker.java:145-164).
pub fn optional_handle_method_info<S: BuildHasher + Clone>(
    inputs: &OptionalHandleMethodInfoInputs<'_>,
    outputs: &mut OptionalHandleMethodInfoOutputs<'_, S>,
) {
    let abc = inputs.abc;
    let index = inputs.index;
    let script_index = inputs.script_index;
    let script_trait_index = inputs.script_trait_index;
    let class_index = inputs.class_index;
    let trait_index = inputs.trait_index;
    let walk_type = inputs.walk_type;
    let initializer = inputs.initializer;
    let walker = &mut *outputs.walker;
    let handled_bodies = &mut *outputs.handled_bodies;
    let handled_infos = &mut *outputs.handled_infos;
    let call_stack = &mut *outputs.call_stack;

    if handled_infos.contains(&index) {
        return;
    }
    handled_infos.insert(index);
    if call_stack.contains(&index) {
        return;
    }
    call_stack.push(index);
    walker.handle_method_info(
        call_stack,
        &HandleMethodInfoInputs {
            abc,
            index,
            script_index,
            script_trait_index,
            class_index,
            trait_index,
            walk_type,
            initializer,
        },
    );
    let body_index = find_body_index(abc, index);
    if body_index > -1 {
        optional_handle_method_body(
            &OptionalHandleMethodBodyInputs {
                abc,
                index: body_index,
                script_index,
                script_trait_index,
                class_index,
                trait_index,
                walk_type,
                initializer,
            },
            &mut OptionalHandleMethodBodyOutputs {
                walker,
                handled_bodies,
                handled_infos,
                call_stack,
            },
        );
    }
    call_stack.pop();
}

/// Read-only inputs of [`optional_handle_method_body`].
pub struct OptionalHandleMethodBodyInputs<'a> {
    pub abc: &'a Abc,
    pub index: i32,
    pub script_index: i32,
    pub script_trait_index: i32,
    pub class_index: i32,
    pub trait_index: i32,
    pub walk_type: WalkType,
    pub initializer: bool,
}

/// Mutable outputs of [`optional_handle_method_body`].
pub struct OptionalHandleMethodBodyOutputs<'a, S> {
    pub walker: &'a mut dyn AbcWalker,
    pub handled_bodies: &'a mut HashSet<i32, S>,
    pub handled_infos: &'a mut HashSet<i32, S>,
    pub call_stack: &'a mut Vec<i32>,
}

/// Optional method-body handling (Java
/// `optionalHandleMethodBody`, ABCWalker.java:181-196;
/// the handled-classes argument quirk at line 195 is
/// ported as a snapshot clone of the infos set — the
/// classes set is never inserted into upstream, so this
/// differs only for a body-trait class whose index
/// enters the infos set during the same body-trait
/// walk; documented deviation).
pub fn optional_handle_method_body<S: BuildHasher + Clone>(
    inputs: &OptionalHandleMethodBodyInputs<'_>,
    outputs: &mut OptionalHandleMethodBodyOutputs<'_, S>,
) {
    let abc = inputs.abc;
    let index = inputs.index;
    let script_index = inputs.script_index;
    let script_trait_index = inputs.script_trait_index;
    let class_index = inputs.class_index;
    let trait_index = inputs.trait_index;
    let walk_type = inputs.walk_type;
    let initializer = inputs.initializer;
    let walker = &mut *outputs.walker;
    let handled_bodies = &mut *outputs.handled_bodies;
    let handled_infos = &mut *outputs.handled_infos;
    let call_stack = &mut *outputs.call_stack;

    if handled_bodies.contains(&index) {
        return;
    }
    handled_bodies.insert(index);
    walker.handle_method_body(HandleMethodBodyInputs {
        abc,
        index,
        script_index,
        class_index,
        trait_index,
        walk_type,
        initializer,
    });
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
                    &OptionalHandleMethodInfoInputs {
                        abc,
                        index: operand,
                        script_index,
                        script_trait_index,
                        class_index,
                        trait_index,
                        walk_type,
                        initializer,
                    },
                    &mut OptionalHandleMethodInfoOutputs {
                        walker,
                        handled_bodies,
                        handled_infos,
                        call_stack,
                    },
                );
            }
        }
    }
    // Java ABCWalker.java:195 passes handledMethodInfos
    // where handledClasses belongs (see doc above).
    let infos_as_classes = handled_infos.clone();
    walk_traits(
        walk_type,
        &WalkTraitsInputs {
            abc,
            traits: &body.traits,
            script_index,
            script_trait_index,
            class_index,
            trait_index,
            body_index: index,
            handled_classes: &infos_as_classes,
        },
        &mut WalkTraitsOutputs {
            walker,
            handled_bodies,
            handled_infos,
            call_stack,
        },
    );
}
