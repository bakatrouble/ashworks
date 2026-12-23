// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/ActionDefineFunctionPushRegistersCleaner.java`:
//! unwraps the Flash-IDE register save/restore
//! prologue/epilogue injected around
//! `ActionDefineFunction` bodies (straight-line,
//! StackSwap-return, try/finally and jump-separated
//! shapes).
//!
//! Split map: this module holds the entry point,
//! the straight-line `cleanPushRegisters` core and
//! shared helpers; `restore_shapes` holds the
//! try/finally + StackSwap variants and
//! `matchesRestore`/`removeRegisterPushes`;
//! `jump_separated` holds the shuffled-prologue
//! variant and `followJumps`.
//!
//! Documented deviations: Java `IndexOutOfBounds`
//! paths return `false` (no cleaning) instead of
//! throwing; identity-keyed Java maps/lookups
//! (`HashMap<ActionPush, ...>`, `indexOf`) port as
//! boxed-action pointer keys (arena/list clones
//! elsewhere make object identity positional).

/// Shared helpers.
pub mod helpers;
/// Jump-separated (shuffled) prologue variant.
pub mod jump_follow;
pub mod jump_separated;
/// Try/finally and StackSwap restore shapes.
pub mod restore_shapes;

use crate::flash::action::action_list::ActionList;
use crate::flash::action::reader::list::{container_sizes, header_len};
use crate::flash::action::reader::mutate::get_index_by_address;
use crate::flash::action::swf5::field::ActionDefineFunction;
use crate::flash::helpers::swf_decompiler_plugin::SWFDecompilerListener;
use crate::flash::swf::container::Swf;
use helpers::{
    PushFinishScan, push_registers_collect, push_registers_finish, push_registers_rewrite,
    push_values, scan_push_registers_return,
};

/// Cleaner for ActionDefineFunction push registers
/// (Java class doc: Flash IDE lower-format export
/// wraps bodies in register save/restore pushes
/// and jumps to a popping epilogue).
pub struct ActionDefineFunctionPushRegistersCleaner;

impl ActionDefineFunctionPushRegistersCleaner {
    /// Called when an action list is parsed (Java
    /// `actionListParsed`).
    pub fn action_list_parsed(&self, actions: &mut ActionList) {
        Self::clean_action_define_functions(actions);
    }

    /// Cleans every `ActionDefineFunction` body,
    /// innermost-last by reverse index order (Java
    /// `cleanActionDefineFunctions`).
    fn clean_action_define_functions(actions: &mut ActionList) {
        let mut i = i32::try_from(actions.len()).unwrap_or(i32::MAX) - 1;
        while i >= 0 {
            if let Some(end_address) = actions.get(i).and_then(|action| {
                action
                    .as_any()
                    .downcast_ref::<ActionDefineFunction>()
                    .map(|_| {
                        let sizes = container_sizes(action).unwrap_or_default();
                        action.get_address()
                            + header_len(action)
                            + sizes.first().copied().unwrap_or(0)
                    })
            }) {
                let last_index = get_index_by_address(&actions.actions, end_address);
                let start_index = i + 1;
                let count = last_index - start_index;
                if !Self::clean_push_registers(actions, start_index, count) {
                    Self::clean_jump_separated_registers(actions, start_index, last_index);
                }
            }
            i -= 1;
        }
    }

    /// Straight-line shape (Java
    /// `cleanPushRegisters`).
    fn clean_push_registers(code: &mut ActionList, start_index: i32, count: i32) -> bool {
        // Java guards count == 0; negative counts
        // (end address unresolved) also decline here.
        if count <= 0 {
            return false;
        }
        let mut pos = start_index;
        let Some(pushed_registers) = push_registers_collect(code, &mut pos) else {
            return false;
        };
        if pushed_registers.is_empty() {
            return false;
        }
        if restore_shapes::clean_try_finally_registers(
            code,
            start_index,
            count,
            pos,
            &pushed_registers,
        ) {
            return true;
        }
        if restore_shapes::clean_stack_swap_returns(code, start_index, count, &pushed_registers) {
            return true;
        }

        let Some((return_reg, pos)) =
            scan_push_registers_return(code, start_index, count, &pushed_registers)
        else {
            return false;
        };

        let Some(finish) = push_registers_finish(code, start_index, pos, return_reg) else {
            return false;
        };
        let PushFinishScan {
            jumps_to_return_positions,
            pos_before_finish_part,
            action_before_finish_part,
            shared_return_target_key,
        } = finish;

        // Replace jumps to the return epilogue with
        // returns (biggest index first, Java TreeSet).
        let (pos_before_finish_part, count) = push_registers_rewrite(
            code,
            jumps_to_return_positions,
            shared_return_target_key,
            action_before_finish_part,
            return_reg,
            pos_before_finish_part,
            count,
        );

        let remove_start_index = pos_before_finish_part + 1;
        let remove_count = start_index + count - remove_start_index;
        code.remove_action_count(
            usize::try_from(remove_start_index).unwrap_or(0),
            usize::try_from(remove_count).unwrap_or(0),
        );
        restore_shapes::remove_register_pushes(
            code,
            start_index,
            i32::try_from(pushed_registers.len()).unwrap_or(i32::MAX),
        );
        true
    }
}

impl SWFDecompilerListener for ActionDefineFunctionPushRegistersCleaner {
    fn action_list_parsed(&self, actions: &mut ActionList, _swf: Option<&Swf>) {
        ActionDefineFunctionPushRegistersCleaner::action_list_parsed(self, actions);
    }
}
