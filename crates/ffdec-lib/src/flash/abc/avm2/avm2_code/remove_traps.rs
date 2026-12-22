// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `AVM2Code.removeTraps`:
//! plugin fire + landed trap removers in
//! upstream order (GetSet/SimpleOld/
//! RegistersOld/ZeroJumpsNullPushes deferred;
//! see `super::super::deobfuscation` module
//! doc).

use crate::flash::helpers::swf_decompiler_plugin::FireAvm2CodeRemoveTrapsArgs;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody, Trait};

use crate::flash::abc::avm2::deobfuscation::{
    get_set, jumps, registers_old, simple_old, zero_jumps_null_pushes,
};
use crate::flash::helpers::swf_decompiler_plugin::fire_avm2_code_remove_traps;

use super::Avm2Code;

/// Arguments for [`remove_traps`].
pub struct RemoveTrapsArgs<'a1, 'a2, 'a3, 'a4> {
    pub body: &'a1 mut MethodBody,
    pub abc: &'a2 Rc<Abc>,
    pub trait_: Option<&'a3 Trait>,
    pub method_info: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub path: &'a4 str,
}

impl Avm2Code {
    /// Removes traps (Java `removeTraps`).
    #[must_use]
    pub fn remove_traps(&mut self, args: RemoveTrapsArgs<'_, '_, '_, '_>) -> i32 {
        let RemoveTrapsArgs {
            body,
            abc,
            trait_,
            method_info,
            script_index,
            class_index,
            is_static,
            path,
        } = args;
        let _ = fire_avm2_code_remove_traps(FireAvm2CodeRemoveTrapsArgs {
            path,
            class_index,
            is_static,
            script_index,
            abc,
            trait_,
            method_info,
            body,
        });
        get_set::avm2_code_remove_traps(self, body, abc, script_index, class_index, is_static);
        simple_old::avm2_code_remove_traps(self, body, abc, script_index, class_index, is_static);
        registers_old::avm2_code_remove_traps(
            self,
            body,
            abc,
            script_index,
            class_index,
            is_static,
        );
        jumps::avm2_code_remove_traps(self, body);
        zero_jumps_null_pushes::avm2_code_remove_traps(self, body);
        1
    }
}
