// SPDX-License-Identifier: LGPL-3.0-or-later
//! Optional handlers of `ABCWalker`
//! (ABCWalker.java:116-196; split of the `walker`
//! module for the layout limit).

use crate::flash::abc::usages::simple::walker::traits_walk::WalkTraitsArgs;
use std::collections::HashSet;
use std::hash::BuildHasher;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::generated::definition_table::DAT_METHOD_INDEX;

use super::find_body_index;
use super::traits_walk::walk_traits;
use super::{AbcWalker, HandleMethodBodyArgs, HandleMethodInfoArgs, WalkType};

/// Arguments for [`optional_handle_class`].
pub struct OptionalHandleClassArgs<'a1, 'a2, 'a3, 'a4, 'a5, S> {
    pub walker: &'a1 mut dyn AbcWalker,
    pub abc: &'a2 Abc,
    pub handled_classes: &'a3 HashSet<i32, S>,
    pub handled_bodies: &'a4 mut HashSet<i32, S>,
    pub handled_infos: &'a5 mut HashSet<i32, S>,
    pub index: i32,
    pub script_index: i32,
    pub script_trait_index: i32,
    pub trait_index: i32,
    pub walk_type: WalkType,
}

/// Optional class handling (Java `optionalHandleClass`,
/// ABCWalker.java:116-128; the handled set is never
/// inserted into upstream — see `walker` module doc).
#[must_use]
pub fn optional_handle_class<S: BuildHasher + Clone>(
    args: OptionalHandleClassArgs<'_, '_, '_, '_, '_, S>,
) -> bool {
    let OptionalHandleClassArgs {
        walker,
        abc,
        handled_classes,
        handled_bodies,
        handled_infos,
        index,
        script_index,
        script_trait_index,
        trait_index,
        walk_type,
    } = args;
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
    optional_handle_method_info(OptionalHandleMethodInfoArgs {
        walker,
        abc,
        handled_bodies,
        handled_infos,
        index: i32::try_from(instance.init_method).unwrap_or(-1),
        script_index,
        script_trait_index,
        class_index: index,
        trait_index: -1,
        walk_type: WalkType::Instance,
        initializer: true,
        call_stack: &mut Vec::new(),
    });
    walk_traits(WalkTraitsArgs {
        walker,
        abc,
        traits: &instance.traits,
        script_index,
        script_trait_index,
        class_index: index,
        trait_index: -1,
        body_index: -1,
        handled_bodies,
        handled_infos,
        handled_classes,
        walk_type: WalkType::Instance,
        call_stack: &mut Vec::new(),
    });
    optional_handle_method_info(OptionalHandleMethodInfoArgs {
        walker,
        abc,
        handled_bodies,
        handled_infos,
        index: i32::try_from(class.init_method).unwrap_or(-1),
        script_index,
        script_trait_index,
        class_index: index,
        trait_index: -1,
        walk_type: WalkType::Class,
        initializer: true,
        call_stack: &mut Vec::new(),
    });
    walk_traits(WalkTraitsArgs {
        walker,
        abc,
        traits: &class.traits,
        script_index,
        script_trait_index,
        class_index: index,
        trait_index: -1,
        body_index: -1,
        handled_bodies,
        handled_infos,
        handled_classes,
        walk_type: WalkType::Class,
        call_stack: &mut Vec::new(),
    });
    true
}

/// Arguments for [`optional_handle_method_info`].
pub struct OptionalHandleMethodInfoArgs<'a1, 'a2, 'a3, 'a4, 'a5, S> {
    pub walker: &'a1 mut dyn AbcWalker,
    pub abc: &'a2 Abc,
    pub handled_bodies: &'a3 mut HashSet<i32, S>,
    pub handled_infos: &'a4 mut HashSet<i32, S>,
    pub index: i32,
    pub script_index: i32,
    pub script_trait_index: i32,
    pub class_index: i32,
    pub trait_index: i32,
    pub walk_type: WalkType,
    pub initializer: bool,
    pub call_stack: &'a5 mut Vec<i32>,
}

/// Optional method-info handling (Java
/// `optionalHandleMethodInfo`, ABCWalker.java:145-164).
pub fn optional_handle_method_info<S: BuildHasher + Clone>(
    args: OptionalHandleMethodInfoArgs<'_, '_, '_, '_, '_, S>,
) {
    let OptionalHandleMethodInfoArgs {
        walker,
        abc,
        handled_bodies,
        handled_infos,
        index,
        script_index,
        script_trait_index,
        class_index,
        trait_index,
        walk_type,
        initializer,
        call_stack,
    } = args;
    if handled_infos.contains(&index) {
        return;
    }
    handled_infos.insert(index);
    if call_stack.contains(&index) {
        return;
    }
    call_stack.push(index);
    walker.handle_method_info(HandleMethodInfoArgs {
        abc,
        index,
        script_index,
        script_trait_index,
        class_index,
        trait_index,
        walk_type,
        initializer,
        call_stack,
    });
    let body_index = find_body_index(abc, index);
    if body_index > -1 {
        optional_handle_method_body(OptionalHandleMethodBodyArgs {
            walker,
            abc,
            handled_bodies,
            handled_infos,
            index: body_index,
            script_index,
            script_trait_index,
            class_index,
            trait_index,
            walk_type,
            initializer,
            call_stack,
        });
    }
    call_stack.pop();
}

/// Arguments for [`optional_handle_method_body`].
pub struct OptionalHandleMethodBodyArgs<'a1, 'a2, 'a3, 'a4, 'a5, S> {
    pub walker: &'a1 mut dyn AbcWalker,
    pub abc: &'a2 Abc,
    pub handled_bodies: &'a3 mut HashSet<i32, S>,
    pub handled_infos: &'a4 mut HashSet<i32, S>,
    pub index: i32,
    pub script_index: i32,
    pub script_trait_index: i32,
    pub class_index: i32,
    pub trait_index: i32,
    pub walk_type: WalkType,
    pub initializer: bool,
    pub call_stack: &'a5 mut Vec<i32>,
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
    args: OptionalHandleMethodBodyArgs<'_, '_, '_, '_, '_, S>,
) {
    let OptionalHandleMethodBodyArgs {
        walker,
        abc,
        handled_bodies,
        handled_infos,
        index,
        script_index,
        script_trait_index,
        class_index,
        trait_index,
        walk_type,
        initializer,
        call_stack,
    } = args;
    if handled_bodies.contains(&index) {
        return;
    }
    handled_bodies.insert(index);
    walker.handle_method_body(HandleMethodBodyArgs {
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
                optional_handle_method_info(OptionalHandleMethodInfoArgs {
                    walker,
                    abc,
                    handled_bodies,
                    handled_infos,
                    index: operand,
                    script_index,
                    script_trait_index,
                    class_index,
                    trait_index,
                    walk_type,
                    initializer,
                    call_stack,
                });
            }
        }
    }
    // Java ABCWalker.java:195 passes handledMethodInfos
    // where handledClasses belongs (see doc above).
    let infos_as_classes = handled_infos.clone();
    walk_traits(WalkTraitsArgs {
        walker,
        abc,
        traits: &body.traits,
        script_index,
        script_trait_index,
        class_index,
        trait_index,
        body_index: index,
        handled_bodies,
        handled_infos,
        handled_classes: &infos_as_classes,
        walk_type,
        call_stack,
    });
}
