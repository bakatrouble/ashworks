// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundles for the declaration handlers in
//! `inject_handlers_ir` (split out for the 400-line
//! layout limit).

use ash_abc_core::structured::Trait;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::ir::ExprRef;

use super::inject_handlers_ir::{DeclaredSlotIr, ListCtx};

/// Read-only inputs of [`handle_set_property_declaration_ir`].
pub(super) struct HandleSetPropertyDeclarationIrInputs<'a> {
    pub target: &'a ExprRef,
    pub value: Option<&'a ExprRef>,
    pub compound_op: Option<&'a str>,
    pub is_current: bool,
    pub index: usize,
    pub param_names: &'a [String],
    pub trait_entries: &'a [(String, Trait)],
    pub constants: &'a Avm2ConstantPool,
}

/// Mutable outputs of [`handle_set_property_declaration_ir`].
pub(super) struct HandleSetPropertyDeclarationIrOutputs<'a, 'b> {
    pub items: &'a mut ListCtx<'b>,
    pub inserted: &'a mut usize,
    pub declared_slots: &'a mut Vec<DeclaredSlotIr>,
    pub declared_properties: &'a mut Vec<String>,
}

/// Read-only inputs of [`handle_set_slot_declaration_ir`].
pub(super) struct HandleSetSlotDeclarationIrInputs<'a> {
    pub target: &'a ExprRef,
    pub value: Option<&'a ExprRef>,
    pub compound_op: Option<&'a str>,
    pub is_current: bool,
    pub index: usize,
    pub param_names: &'a [String],
    pub trait_entries: &'a [(String, Trait)],
    pub constants: &'a Avm2ConstantPool,
}

/// Mutable outputs of [`handle_set_slot_declaration_ir`].
pub(super) struct HandleSetSlotDeclarationIrOutputs<'a, 'b> {
    pub items: &'a mut ListCtx<'b>,
    pub inserted: &'a mut usize,
    pub declared_slots: &'a mut Vec<DeclaredSlotIr>,
    pub declared_properties: &'a mut Vec<String>,
}
