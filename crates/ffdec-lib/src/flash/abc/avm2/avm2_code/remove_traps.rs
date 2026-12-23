// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `AVM2Code.removeTraps`:
//! plugin fire + landed trap removers in
//! upstream order (GetSet/SimpleOld/
//! RegistersOld/ZeroJumpsNullPushes deferred;
//! see `super::super::deobfuscation` module
//! doc).

use crate::flash::helpers::swf_decompiler_plugin::FireAvm2CodeRemoveTrapsInputs;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody, Trait};

use crate::flash::abc::avm2::deobfuscation::{
    get_set, jumps, register_search, simple_walk, zero_jumps_null_pushes,
};
use crate::flash::helpers::swf_decompiler_plugin::fire_avm2_code_remove_traps;

use super::Avm2Code;

/// Dialect-side trap removal on [`Avm2Code`].
pub trait Avm2CodeRemoveTrapsExt {
    /// Removes traps (Java `removeTraps`).
    fn remove_traps(&mut self, args: RemoveTrapsInputs) -> i32;
}

/// Arguments for [`remove_traps`].
pub struct RemoveTrapsInputs<'a> {
    pub body: &'a mut MethodBody,
    pub abc: &'a Rc<Abc>,
    pub trait_: Option<&'a Trait>,
    pub method_info: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub path: &'a str,
}

impl Avm2CodeRemoveTrapsExt for Avm2Code {
    /// Removes traps (Java `removeTraps`).
    fn remove_traps(&mut self, args: RemoveTrapsInputs) -> i32 {
        let RemoveTrapsInputs {
            body,
            abc,
            trait_,
            method_info,
            script_index,
            class_index,
            is_static,
            path,
        } = args;
        let _ = fire_avm2_code_remove_traps(FireAvm2CodeRemoveTrapsInputs {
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
        simple_walk::avm2_code_remove_traps(self, body, abc, script_index, class_index, is_static);
        register_search::avm2_code_remove_traps(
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
