// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundles for the declaration handlers in
//! `inject_handlers_ir` (split out for the 400-line
//! layout limit).

use std::collections::HashSet;

use ash_abc_core::structured::Trait;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::ir::ExprRef;

use super::inject_handlers_ir::{DeclaredSlotIr, ListCtx};

/// Arguments for
/// [`super::inject_handlers_ir::handle_set_property_declaration_ir`].
pub(super) struct HandleSetPropertyDeclarationIrArgs<
    'a1,
    'a2,
    'a3,
    'a4,
    'a5,
    'a6,
    'a7,
    'a8,
    'a9,
    'a10,
    'a11,
    'a12,
> {
    pub target: &'a1 ExprRef,
    pub value: Option<&'a2 ExprRef>,
    pub compound_op: Option<&'a3 str>,
    pub is_current: bool,
    pub index: usize,
    pub items: &'a5 mut ListCtx<'a4>,
    pub inserted: &'a6 mut usize,
    pub param_names: &'a7 [String],
    pub trait_entries: &'a8 [(String, Trait)],
    pub constants: &'a9 Avm2ConstantPool,
    pub used_deobfuscations: &'a10 HashSet<String>,
    pub declared_slots: &'a11 mut Vec<DeclaredSlotIr>,
    pub declared_properties: &'a12 mut Vec<String>,
}

/// Arguments for
/// [`super::inject_handlers_ir::handle_set_slot_declaration_ir`].
pub(super) struct HandleSetSlotDeclarationIrArgs<
    'a1,
    'a2,
    'a3,
    'a4,
    'a5,
    'a6,
    'a7,
    'a8,
    'a9,
    'a10,
    'a11,
    'a12,
> {
    pub target: &'a1 ExprRef,
    pub value: Option<&'a2 ExprRef>,
    pub compound_op: Option<&'a3 str>,
    pub is_current: bool,
    pub index: usize,
    pub items: &'a5 mut ListCtx<'a4>,
    pub inserted: &'a6 mut usize,
    pub param_names: &'a7 [String],
    pub trait_entries: &'a8 [(String, Trait)],
    pub constants: &'a9 Avm2ConstantPool,
    pub used_deobfuscations: &'a10 HashSet<String>,
    pub declared_slots: &'a11 mut Vec<DeclaredSlotIr>,
    pub declared_properties: &'a12 mut Vec<String>,
}
