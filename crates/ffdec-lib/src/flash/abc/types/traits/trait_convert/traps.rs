// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of the `Trait.removeTraps`
//! hierarchy + `Traits.removeTraps` over
//! in-tree records.
//!
//! Documented deviation: Java edits the
//! owning ABC's bodies in place; the port's
//! ABCs are immutable snapshots, so bodies
//! are cloned, trap-removed, and only the
//! count is returned (edits are not written
//! back).

use std::rc::Rc;

use abc::structured::{Abc, MethodBody, Trait};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::types::method_body::method_body_remove_traps;

fn find_body(abc: &Abc, method_index: u32) -> Option<&MethodBody> {
    abc.bodies.iter().find(|body| body.method == method_index)
}

#[allow(
    clippy::too_many_arguments,
    reason = "Java removeTraps arity mirrors the upstream signature"
)]
fn body_remove_traps(
    abc: &Rc<Abc>,
    method_index: u32,
    trait_: &Trait,
    script_index: i32,
    class_index: i32,
    is_static: bool,
    path: &str,
) -> i32 {
    let Some(body) = find_body(abc, method_index) else {
        return 0;
    };
    let mut cloned = body.clone();
    let mut code = Avm2Code::from_code_bytes(&cloned.code, Some(&cloned));
    code.mark_virtual_addresses();
    method_body_remove_traps(
        &mut code,
        &mut cloned,
        abc,
        Some(trait_),
        script_index,
        class_index,
        is_static,
        path,
    )
}

/// Trap-removal count for one trait (Java
/// polymorphic `Trait.removeTraps`).
#[allow(
    clippy::too_many_arguments,
    reason = "Java removeTraps arity mirrors the upstream signature"
)]
#[must_use]
pub fn trait_remove_traps(
    abc: &Rc<Abc>,
    trait_: &Trait,
    script_index: i32,
    class_index: i32,
    is_static: bool,
    path: &str,
) -> i32 {
    match trait_.tag() {
        1..=3 | 5 => body_remove_traps(
            abc,
            trait_.method_info(),
            trait_,
            script_index,
            class_index,
            is_static,
            path,
        ),
        4 => {
            let class_pos = usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX);
            let (Some(instance), Some(class)) =
                (abc.instances.get(class_pos), abc.classes.get(class_pos))
            else {
                return 0;
            };
            let class_index = i32::try_from(class_pos).unwrap_or(i32::MAX);
            let mut ret = 0;
            ret += body_remove_traps(
                abc,
                instance.init_method,
                trait_,
                script_index,
                class_index,
                false,
                path,
            );
            ret += body_remove_traps(
                abc,
                class.init_method,
                trait_,
                script_index,
                class_index,
                true,
                path,
            );
            ret += traits_remove_traps(
                abc,
                &instance.traits,
                script_index,
                class_index,
                false,
                path,
            );
            ret += traits_remove_traps(abc, &class.traits, script_index, class_index, true, path);
            ret
        }
        _ => 0,
    }
}

/// Trap-removal count for a trait list (Java
/// `Traits.removeTraps`).
#[allow(
    clippy::too_many_arguments,
    reason = "Java removeTraps arity mirrors the upstream signature"
)]
#[must_use]
pub fn traits_remove_traps(
    abc: &Rc<Abc>,
    traits: &[Trait],
    script_index: i32,
    class_index: i32,
    is_static: bool,
    path: &str,
) -> i32 {
    traits
        .iter()
        .map(|trait_| trait_remove_traps(abc, trait_, script_index, class_index, is_static, path))
        .sum()
}
