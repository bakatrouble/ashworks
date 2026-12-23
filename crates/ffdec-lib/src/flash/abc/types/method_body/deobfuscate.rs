// SPDX-License-Identifier: LGPL-3.0-or-later
//! Deobfuscation dispatch of `MethodBody`
//! (split of `method_body/mod.rs` for the
//! layout limit).

use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody, Trait};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::deobfuscation::DeobfuscationLevel;

use super::{MethodBodyRemoveTrapsInputs, method_body_remove_traps};

/// Read-only inputs of [`method_body_deobfuscate`].
pub struct MethodBodyDeobfuscateInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub level: DeobfuscationLevel,
    pub trait_: Option<&'a Trait>,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub path: &'a str,
}

/// Mutable outputs of [`method_body_deobfuscate`].
pub struct MethodBodyDeobfuscateOutputs<'a> {
    pub code: &'a mut Avm2Code,
    pub body: &'a mut MethodBody,
}

/// Deobfuscation dispatch (Java
/// `MethodBody.deobfuscate`; the parent-tag
/// modified flag has no port counterpart).
pub fn method_body_deobfuscate(
    inputs: &MethodBodyDeobfuscateInputs<'_>,
    outputs: &mut MethodBodyDeobfuscateOutputs<'_>,
) {
    let abc = inputs.abc;
    let level = inputs.level;
    let trait_ = inputs.trait_;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let is_static = inputs.is_static;
    let path = inputs.path;
    let code = &mut *outputs.code;
    let body = &mut *outputs.body;

    match level {
        DeobfuscationLevel::RemoveDeadCode => {
            code.remove_dead_code(body);
        }
        DeobfuscationLevel::RemoveTraps => {
            let _ = method_body_remove_traps(MethodBodyRemoveTrapsInputs {
                code,
                body,
                abc,
                trait_,
                script_index,
                class_index,
                is_static,
                path,
            });
        }
    }
}
