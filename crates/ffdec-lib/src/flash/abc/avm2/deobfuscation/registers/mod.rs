// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `AVM2DeobfuscatorRegisters.java`:
//! speculative single-assignment register
//! inlining over `LocalDataArea` execution (see
//! `visit`), delegating folds to `simple`.
//! Java does not call this variant from
//! `AVM2Code.removeTraps` (the Old variant runs
//! there).
//!
//! Documented deviations:
//! - Working bodies/codes are cloned pairs
//!   (Java clones `MethodBody` whose code is
//!   shared); results copy back into the caller's
//!   body/code at the end (RegistersOld precedent).
//! - Jump-target resolution failures abandon the
//!   register search instead of throwing
//!   `TranslateException` (RegistersOld precedent).

pub mod helpers;
pub mod visit;

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_code::Avm2CodeDupExt;

use super::simple;
use super::simple_walk::{is_get_local, is_set_local, local_reserved_count};

use visit::get_first_register_setter;

/// Trap removal entry (Java `avm2CodeRemoveTraps`,
/// AVM2DeobfuscatorRegisters.java:119-183).
pub fn avm2_code_remove_traps(
    code: &mut Avm2Code,
    body: &mut MethodBody,
    abc: &Rc<Abc>,
    _script_index: i32,
    _class_index: i32,
    _is_static: bool,
) {
    code.remove_dead_code(body);
    let mut work_body = body.clone();
    let mut work_code = code.dup();

    let mut ignored_regs: HashSet<i32> = (0..local_reserved_count(abc, &work_body)).collect();
    let mut listed_regs: Vec<i32> = Vec::new();
    let mut listed_bodies: Vec<(MethodBody, Avm2Code)> = Vec::new();
    let mut ignored_gets: HashSet<i32> = HashSet::new();

    loop {
        let before = (work_body.clone(), work_code.dup());
        let Some((set_reg, assignment)) =
            get_first_register_setter(&work_code, &work_body, abc, &ignored_regs, &ignored_gets)
        else {
            break;
        };

        if let Some(lindex) = listed_regs.iter().position(|reg| *reg == set_reg) {
            // Second assignment: roll back to the body
            // before this register was listed and ignore it.
            let (rolled_body, rolled_code) = (
                listed_bodies[lindex].0.clone(),
                listed_bodies[lindex].1.dup(),
            );
            work_body = rolled_body;
            work_code = rolled_code;
            ignored_regs.insert(set_reg);
            for i in (lindex..listed_regs.len()).rev() {
                let reg = listed_regs.remove(i);
                listed_bodies.remove(i);
                ignored_gets.remove(&reg);
            }
            continue;
        }

        if is_set_local(assignment.definition.code) || is_get_local(assignment.definition.code) {
            simple::remove_obfuscation_ifs(&mut work_code, &mut work_body, abc, Some(&assignment));
        }
        if is_get_local(assignment.definition.code) {
            ignored_gets.insert(set_reg);
        }
        listed_regs.push(set_reg);
        listed_bodies.push(before);
    }

    work_code.remove_dead_code(&mut work_body);
    *body = work_body;
    *code = work_code;
}
