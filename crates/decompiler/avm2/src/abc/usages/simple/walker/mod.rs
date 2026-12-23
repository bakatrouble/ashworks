// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `ABCWalker.java`
//! (flash/abc/usages/simple/ABCWalker.java:39-388)
//! onto in-tree `ash_abc_core::structured::Abc` records.
//! Java's protected hooks become a trait with default
//! no-op bodies; `walkABC` becomes [`walk_abc`]. The
//! driver lives in `drive`, the optional handlers in
//! `optional`, and the trait walk in `traits_walk`
//! (layout-gate split of the single Java file).
//!
//! Documented deviations / upstream quirks preserved:
//! - `handledClasses` is checked but never inserted
//!   into upstream (ABCWalker.java:76,116-119), so a
//!   class hook can fire repeatedly; preserved.
//! - `optionalHandleMethodBody` passes the
//!   handled-method-infos set as the handled-classes
//!   set to `walkTraits` (ABCWalker.java:195); ported
//!   as a snapshot clone (see `optional` module doc).
//! - Body lookup is last-wins over `bodies`
//!   (ABCMethodIndexing `createBodyIdxFromMethodIdxMap`,
//!   ABCMethodIndexing.java:60-72), matching the
//!   multiname detector's `find_body`.
//! - Instruction operands come from decoding the
//!   body bytes (Java `body.getCode().code`).

pub mod drive;
pub mod optional;
pub mod traits_walk;

pub use drive::walk_abc;

use ash_abc_core::structured::{Abc, Trait};

/// Walk context (Java `ABCWalker.WalkType`,
/// ABCWalker.java:44-61).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkType {
    /// Orphan (Java `Orphan`).
    Orphan,
    /// Script (Java `Script`).
    Script,
    /// Class (Java `Class`).
    Class,
    /// Instance (Java `Instance`).
    Instance,
}

/// Arguments for [`AbcWalker::handle_method_info`].
/// Read-only inputs of [`handle_method_info`].
pub struct HandleMethodInfoInputs<'a> {
    pub abc: &'a Abc,
    pub index: i32,
    pub script_index: i32,
    pub script_trait_index: i32,
    pub class_index: i32,
    pub trait_index: i32,
    pub walk_type: WalkType,
    pub initializer: bool,
}

/// Arguments for [`AbcWalker::handle_method_body`].
pub struct HandleMethodBodyInputs<'a1> {
    pub abc: &'a1 Abc,
    pub index: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub trait_index: i32,
    pub walk_type: WalkType,
    pub initializer: bool,
}

/// Walker hooks (Java `ABCWalker` protected methods,
/// ABCWalker.java:270-387; all default to no-ops).
pub trait AbcWalker {
    /// Handle method info (Java `handleMethodInfo`).
    fn handle_method_info(&mut self, _call_stack: &[i32], _inputs: &HandleMethodInfoInputs<'_>) {}

    /// Handle method body (Java `handleMethodBody`).
    fn handle_method_body(&mut self, _args: HandleMethodBodyInputs<'_>) {}

    /// Handle class (Java `handleClass`).
    fn handle_class(
        &mut self,
        _abc: &Abc,
        _index: i32,
        _script_index: i32,
        _trait_index: i32,
        _walk_type: WalkType,
    ) {
    }

    /// Handle script (Java `handleScript`).
    fn handle_script(&mut self, _abc: &Abc, _index: i32) {}

    /// Handle trait slot const (Java
    /// `handleTraitSlotConst`).
    fn handle_trait_slot_const(
        &mut self,
        _walk_type: WalkType,
        _call_stack: &[i32],
        _inputs: &HandleTraitSlotConstInputs<'_>,
    ) {
    }

    /// Handle trait method/getter/setter (Java
    /// `handleTraitMethodGetterSetter`).
    fn handle_trait_method_getter_setter(
        &mut self,
        _args: HandleTraitMethodGetterSetterInputs<'_, '_>,
    ) {
    }

    /// Handle trait function (Java `handleTraitFunction`).
    fn handle_trait_function(&mut self, _args: HandleTraitFunctionInputs<'_, '_>) {}

    /// Handle trait class (Java `handleTraitClass`).
    fn handle_trait_class(
        &mut self,
        _abc: &Abc,
        _trait_: &Trait,
        _script_index: i32,
        _script_trait_index: i32,
    ) {
    }

    /// Handle metadata info (Java `handleMetadataInfo`).
    fn handle_metadata_info(&mut self, _inputs: &HandleMetadataInfoInputs<'_>) {}
}

/// Arguments for [`AbcWalker::handle_trait_slot_const`].
/// Read-only inputs of [`handle_trait_slot_const`].
pub struct HandleTraitSlotConstInputs<'a> {
    pub abc: &'a Abc,
    pub trait_: &'a Trait,
    pub script_index: i32,
    pub script_trait_index: i32,
    pub class_index: i32,
    pub trait_index: i32,
    pub body_index: i32,
    pub body_trait_index: i32,
}

/// Arguments for [`AbcWalker::handle_trait_method_getter_setter`].
pub struct HandleTraitMethodGetterSetterInputs<'a1, 'a2> {
    pub abc: &'a1 Abc,
    pub trait_: &'a2 Trait,
    pub script_index: i32,
    pub script_trait_index: i32,
    pub class_index: i32,
    pub trait_index: i32,
    pub walk_type: WalkType,
}

/// Arguments for [`AbcWalker::handle_trait_function`].
pub struct HandleTraitFunctionInputs<'a1, 'a2> {
    pub abc: &'a1 Abc,
    pub trait_: &'a2 Trait,
    pub script_index: i32,
    pub script_trait_index: i32,
    pub class_index: i32,
    pub trait_index: i32,
    pub walk_type: WalkType,
}

/// Arguments for [`AbcWalker::handle_metadata_info`].
/// Read-only inputs of [`handle_metadata_info`].
pub struct HandleMetadataInfoInputs<'a> {
    pub abc: &'a Abc,
    pub index: i32,
    pub script_index: i32,
    pub script_trait_index: i32,
    pub trait_index: i32,
    pub walk_type: WalkType,
}

/// Last body index for a method info, -1 when absent
/// (Java `ABC.findBodyIndex` /
/// `ABCMethodIndexing.findMethodBodyIndex(int)`,
/// ABC.java:1397-1399, ABCMethodIndexing.java:97-104;
/// last-wins map, ABCMethodIndexing.java:60-72).
#[must_use]
pub fn find_body_index(abc: &Abc, method_info: i32) -> i32 {
    if method_info < 0
        || usize::try_from(method_info).map_or(true, |index| index >= abc.methods.len())
    {
        return -1;
    }
    let target = u32::try_from(method_info).unwrap_or(0);
    abc.bodies
        .iter()
        .rposition(|body| body.method == target)
        .map_or(-1, |pos| i32::try_from(pos).unwrap_or(i32::MAX))
}
