// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of the pre-translation action cleaners
//! (`ActionDefineFunctionPushRegistersCleaner`,
//! `ActionDebugResolveCleaner`,
//! `ActionClassHeaderCrippler`) and the
//! `cleanActionsForDecompilation` wiring in
//! `Action.actionsToTree`.
//!
//! Documented deviations: Java `InterruptedException`
//! / `CancellableWorker` cancellation is dropped (no
//! interruption model in the port); paths where Java
//! would throw `IndexOutOfBoundsException` return
//! `false` (no cleaning) instead; the catch-all in
//! `cleanActionsForDecompilation` is dropped (the
//! ported cleaners signal mismatch by returning
//! `false`, they do not throw).

/// Tree operation hook (Java `ActionTreeOperation`).
pub mod action_tree_operation;
/// Class-header crippler (Java
/// `ActionClassHeaderCrippler`).
pub mod class_header_crippler;
/// `cleanActionsForDecompilation` +
/// `actionsToTree` wiring (Java `Action.java`
/// statics).
pub mod clean_actions;
/// Debug-resolve wrapper cleaner (Java
/// `ActionDebugResolveCleaner`).
pub mod debug_resolve_cleaner;
/// DefineFunction push-register cleaner (Java
/// `ActionDefineFunctionPushRegistersCleaner`).
pub mod push_registers_cleaner;

pub use action_tree_operation::ActionTreeOperation;
pub use class_header_crippler::ActionClassHeaderCrippler;
pub use clean_actions::{
    DEOBFUSCATE_AS12_REMOVE_GLOBAL_DEBUG_RESOLVE, actions_to_tree, clean_actions_for_decompilation,
};
pub use debug_resolve_cleaner::ActionDebugResolveCleaner;
pub use push_registers_cleaner::ActionDefineFunctionPushRegistersCleaner;
