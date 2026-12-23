// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR ports of the `injectDeclarations` sub-handlers
//! (Java inline blocks in `AVM2Code.injectDeclarations`;
//! legacy ports in `inject_declaration_handlers.rs`):
//! for-in loop objects and set-property/set-slot
//! declaration creation over IR statements/expressions.

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::Trait;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::ins_behavior::multiname_to_type::multiname_to_type;
use crate::graph::type_item::TypeItem;
use crate::ir::convert::convert_ty_opt;
use crate::ir::{Expr, ExprKind, ExprRef, Stmt, TypeExpr};

use super::declaration_handler_inputs::{
    HandleSetPropertyDeclarationIrInputs, HandleSetPropertyDeclarationIrOutputs,
    HandleSetSlotDeclarationIrInputs, HandleSetSlotDeclarationIrOutputs,
};
use super::inject_declare_ir::{DeclAssign, DeclaredRegisters, handle_declare_reg_ir};
use crate::flash::abc::avm2::avm2_code::inject_declare_ir::DeclWrapped;
use crate::flash::abc::avm2::avm2_code::inject_declare_ir::declared_ty;

/// Declared slot registry entry (Java `Slot`): scope plus
/// slot name (legacy keys the multiname by pool index;
/// the IR name is already resolved at conversion).
#[derive(Debug, Clone)]
pub struct DeclaredSlotIr {
    /// Scope expression.
    pub scope: ExprRef,
    /// Slot property name.
    pub name: Rc<str>,
    /// Stored multiname index (legacy `Slot.multinameIndex`;
    /// the already-declared lookup compares it through
    /// `getString`, mirroring the legacy port exactly).
    pub name_index: i32,
}

/// Stand-in new-activation scope expression (Java
/// `new NewActivationAVM2Item(null, null)`).
#[must_use]
pub fn new_activation_expr() -> ExprRef {
    Expr::new(ExprKind::Opaque {
        name: Rc::from("NewActivationAvm2Item"),
        rendered: Rc::from("§§newactivation()"),
        prec: 0,
    })
}

/// Trait type as an IR type (Java
/// `AbcIndexing.multinameToType`, unbounded on failure).
#[must_use]
pub fn trait_type_ir<S: std::hash::BuildHasher + Clone>(
    constants: &Avm2ConstantPool,
    used_deobfuscations: &HashSet<String, S>,
    trait_: &Trait,
) -> Option<TypeExpr> {
    let type_index = i32::try_from(trait_.type_or_target).unwrap_or(i32::MAX);
    let item = multiname_to_type(constants, used_deobfuscations, type_index)
        .unwrap_or_else(TypeItem::unbounded_boxed);
    convert_ty_opt(Some(item))
}

/// Whether an expression is the new-activation stand-in.
#[must_use]
pub fn is_new_activation(expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "NewActivationAvm2Item")
}

/// ForIn/ForEachIn loop-variable declaration (Java inline
/// blocks): types the loop key register (the `in` binary
/// expression's left/object operand), replaced by its
/// declaration-wrapped form when newly declared.
pub(super) fn handle_for_in_object_ir(
    stmt: &mut Stmt,
    minreg: i32,
    declared_registers: &mut DeclaredRegisters,
) {
    let Stmt::ForIn { expr, .. } = stmt else {
        return;
    };
    let ExprKind::Binary {
        op: crate::ir::BinOp::In,
        left,
        right,
        ..
    } = &expr.kind
    else {
        return;
    };
    let ExprKind::Local { reg, ty, .. } = &left.kind else {
        return;
    };
    let reg = *reg;
    let ty = ty.clone();
    let (wrapped, declared_now) = handle_declare_reg_ir(
        minreg,
        &DeclAssign::LocalReg { reg, ty },
        declared_registers,
        reg,
    );
    if declared_now && let Some(DeclWrapped::Expr(wrapped_expr)) = wrapped {
        let new_left = wrapped_expr;
        let new_expr = Expr::at(
            ExprKind::Binary {
                op: crate::ir::BinOp::In,
                left: new_left,
                right: right.clone(),
                coerce_left: None,
                coerce_right: None,
            },
            expr.line,
        );
        *expr = new_expr;
    }
}

/// List being injected (statement list or expression list).
pub(super) enum ListCtx<'a> {
    /// Statement list.
    Stmts(&'a mut Vec<Stmt>),
    /// Expression list (for-init/step).
    Exprs(&'a mut Vec<ExprRef>),
}

impl ListCtx<'_> {
    /// Replaces the item at `index` with a wrapped form.
    pub(super) fn replace_at(&mut self, index: usize, wrapped: DeclWrapped) {
        use crate::flash::abc::avm2::avm2_code::inject_declare_ir::DeclWrapped;
        match self {
            Self::Stmts(items) => {
                items[index] = match wrapped {
                    DeclWrapped::Stmt(s) => s,
                    DeclWrapped::Expr(e) => Stmt::Expr(e),
                };
            }
            Self::Exprs(items) => {
                if let DeclWrapped::Expr(e) = wrapped {
                    items[index] = e;
                }
            }
        }
    }

    /// Inserts a declaration copy (value hidden) before
    /// `index`.
    pub(super) fn insert_decl_at(
        &mut self,
        index: usize,
        target: ExprRef,
        compound_op: Option<&str>,
        ty: Option<&TypeExpr>,
    ) {
        match self {
            Self::Stmts(items) => {
                let dtype = declared_ty(ty);
                items.insert(
                    index,
                    Stmt::Assign {
                        target,
                        value: None,
                        compound: compound_op.map(Rc::from),
                        ty: Some(dtype),
                        declared: true,
                    },
                );
            }
            Self::Exprs(items) => {
                let dtype = declared_ty(ty);
                items.insert(
                    index,
                    Expr::new(ExprKind::Assign {
                        target,
                        value: None,
                        compound: compound_op.map(Rc::from),
                        ty: None,
                        declared_ty: Some(dtype),
                        init_property: false,
                    }),
                );
            }
        }
    }
}

/// SetProperty declaration creation (Java inline block):
/// findproperty-object assignments to trait properties.
pub(super) fn handle_set_property_declaration_ir(
    used_deobfuscations: &HashSet<String>,
    inputs: &HandleSetPropertyDeclarationIrInputs<'_>,
    outputs: &mut HandleSetPropertyDeclarationIrOutputs<'_, '_>,
) {
    let target = inputs.target;
    let value = inputs.value;
    let compound_op = inputs.compound_op;
    let is_current = inputs.is_current;
    let index = inputs.index;
    let param_names = inputs.param_names;
    let trait_entries = inputs.trait_entries;
    let constants = inputs.constants;
    let items = &mut *outputs.items;
    let inserted = &mut *outputs.inserted;
    let declared_slots = &mut *outputs.declared_slots;
    let declared_properties = &mut *outputs.declared_properties;

    // FindProperty object: IR member with empty base.
    let ExprKind::Member {
        base: None,
        eval_name: Some(prop_name),
        ..
    } = &target.kind
    else {
        return;
    };
    if param_names.iter().any(|name| name == prop_name.as_ref()) {
        return;
    }
    if declared_properties
        .iter()
        .any(|name| name == prop_name.as_ref())
    {
        // Already declared: legacy back-link only (no list effect).
        return;
    }
    let Some((_, tsc)) = trait_entries
        .iter()
        .find(|(name, _)| name == prop_name.as_ref())
    else {
        return;
    };
    let ty = trait_type_ir(constants, used_deobfuscations, tsc);
    declared_properties.push(prop_name.to_string());
    declared_slots.push(DeclaredSlotIr {
        scope: new_activation_expr(),
        name: prop_name.clone(),
        name_index: i32::try_from(tsc.name).unwrap_or(i32::MAX),
    });
    if is_current {
        replace_declared(
            items,
            index,
            target.clone(),
            value.cloned(),
            compound_op,
            ty.as_ref(),
        );
    } else {
        items.insert_decl_at(index, target.clone(), compound_op, ty.as_ref());
        *inserted += 1;
    }
}

/// Replaces the current item with its declaration-wrapped
/// form in the list's own shape.
fn replace_declared(
    items: &mut ListCtx<'_>,
    index: usize,
    target: ExprRef,
    value: Option<ExprRef>,
    compound_op: Option<&str>,
    ty: Option<&TypeExpr>,
) {
    use crate::flash::abc::avm2::avm2_code::inject_declare_ir::DeclWrapped;
    let wrapped = match items {
        ListCtx::Stmts(_) => DeclWrapped::Stmt(Stmt::Assign {
            target,
            value,
            compound: compound_op.map(Rc::from),
            ty: Some(declared_ty(ty)),
            declared: true,
        }),
        ListCtx::Exprs(_) => DeclWrapped::Expr(Expr::new(ExprKind::Assign {
            target,
            value,
            compound: compound_op.map(Rc::from),
            ty: None,
            declared_ty: Some(declared_ty(ty)),
            init_property: false,
        })),
    };
    items.replace_at(index, wrapped);
}

/// SetSlot declaration creation (Java inline block):
/// activation-scope slot assignments.
pub(super) fn handle_set_slot_declaration_ir(
    used_deobfuscations: &HashSet<String>,
    inputs: &HandleSetSlotDeclarationIrInputs<'_>,
    outputs: &mut HandleSetSlotDeclarationIrOutputs<'_, '_>,
) {
    let target = inputs.target;
    let value = inputs.value;
    let compound_op = inputs.compound_op;
    let is_current = inputs.is_current;
    let index = inputs.index;
    let param_names = inputs.param_names;
    let trait_entries = inputs.trait_entries;
    let constants = inputs.constants;
    let items = &mut *outputs.items;
    let inserted = &mut *outputs.inserted;
    let declared_slots = &mut *outputs.declared_slots;
    let declared_properties = &mut *outputs.declared_properties;

    let ExprKind::Slot {
        display,
        scope: Some(scope),
        slot_name_index,
        ..
    } = &target.kind
    else {
        return;
    };
    if *slot_name_index < 0 {
        return;
    }
    if !is_new_activation(scope) {
        return;
    }
    let slot_name: &str = display;
    if param_names.iter().any(|name| name == slot_name) {
        return;
    }
    // Legacy `slotListIndexOf`: compares
    // `constants.getString(slot.multinameIndex)` (the stored
    // multiname index read as a string index) with the slot
    // name, so begin-declared slots almost never match and
    // assignments re-declare at their sites (master behavior).
    let already_declared = declared_slots
        .iter()
        .any(|slot| constants.get_string(slot.name_index) == slot_name);
    if already_declared {
        // Already declared: legacy back-link only.
        return;
    }
    let ty = trait_entries
        .iter()
        .find(|(name, _)| name == slot_name)
        .and_then(|(_, tsc)| trait_type_ir(constants, used_deobfuscations, tsc));
    declared_slots.push(DeclaredSlotIr {
        scope: scope.clone(),
        name: display.clone(),
        name_index: *slot_name_index,
    });
    declared_properties.push(slot_name.to_string());
    if is_current {
        replace_declared(
            items,
            index,
            target.clone(),
            value.cloned(),
            compound_op,
            ty.as_ref(),
        );
    } else {
        items.insert_decl_at(index, target.clone(), compound_op, ty.as_ref());
        *inserted += 1;
    }
}
