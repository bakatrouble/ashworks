// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `AVM2Code.removeTraps`:
//! plugin fire + landed trap removers in
//! upstream order (GetSet/SimpleOld/
//! RegistersOld/ZeroJumpsNullPushes deferred;
//! see `super::super::deobfuscation` module
//! doc).

use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody, Trait};

use crate::flash::abc::avm2::deobfuscation::{
    get_set, jumps, registers_old, simple_old, zero_jumps_null_pushes,
};
use crate::flash::helpers::swf_decompiler_plugin::fire_avm2_code_remove_traps;

use super::Avm2Code;

impl Avm2Code {
    /// Removes traps (Java `removeTraps`).
    #[expect(
        clippy::too_many_arguments,
        reason = "threaded values cross call layers unchanged; no bundle covers this working set"
    )]
    pub fn remove_traps(
        &mut self,
        body: &mut MethodBody,
        abc: &Rc<Abc>,
        trait_: Option<&Trait>,
        method_info: i32,
        script_index: i32,
        class_index: i32,
        is_static: bool,
        path: &str,
    ) -> i32 {
        fire_avm2_code_remove_traps(
            path,
            class_index,
            is_static,
            script_index,
            abc,
            trait_,
            method_info,
            body,
        );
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
