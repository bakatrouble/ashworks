// SPDX-License-Identifier: LGPL-3.0-or-later
//! Level-0 begin-declared scan + trait pre-declarations
//! and `uniteLocalsDeclarationTypes` for the IR inject
//! walk (Java head block of `injectDeclarations` and
//! `AVM2Code.uniteLocalsDeclarationTypes`; legacy ports
//! in `inject_begin_declarations.rs` /
//! `to_graph_items_helpers.rs`).

use std::rc::Rc;

use crate::ir::query;
use crate::ir::{Expr, ExprKind, ExprRef, Stmt, TypeExpr};

use super::inject_declare_ir::{DeclaredRegisters, declared_ty};
use super::inject_handlers_ir::{DeclaredSlotIr, new_activation_expr, trait_type_ir};
use super::inject_ir::InjectState;

/// Level-0 begin-declared scan plus trait
/// pre-declarations (Java `level == 0` head block).
pub(super) fn begin_declarations_ir(
    state: &mut InjectState<'_>,
    param_names: &[String],
    items: &mut Vec<Stmt>,
    trait_entries: &[(String, abc::structured::Trait)],
    trait_names: &[String],
) {
    let mut begin_declared: Vec<String> = Vec::new();
    for item in items.iter() {
        if is_store_new_activation(item) {
            continue;
        }
        let Some((name, value)) = begin_assign_parts(item) else {
            break;
        };
        let Some(value) = value else { break };
        let uncoerced = get_not_coerced_ir(&value);
        if has_prev_reference_ir(&uncoerced, trait_names, param_names, &begin_declared) {
            break;
        }
        begin_declared.push(name);
    }

    let mut pos = 0usize;
    for trait_name in trait_names {
        if param_names.iter().any(|name| name == trait_name)
            || begin_declared.iter().any(|name| name == trait_name)
        {
            continue;
        }
        let Some(tsc) = trait_entries
            .iter()
            .find(|(entry_name, _)| entry_name == trait_name)
            .map(|(_, trait_)| trait_)
        else {
            continue;
        };
        let ty = trait_type_ir(state.constants, state.used_deobfuscations, tsc);
        let dtype = declared_ty(ty.as_ref());
        state.declared_slots.push(DeclaredSlotIr {
            scope: new_activation_expr(),
            name: Rc::from(trait_name.as_str()),
            name_index: i32::try_from(tsc.name).unwrap_or(i32::MAX),
        });
        state.declared_properties.push(trait_name.clone());
        let target = Expr::new(ExprKind::GetLex {
            display: Rc::from(trait_name.as_str()),
            raw: Rc::from(trait_name.as_str()),
            ty: ty.clone(),
            call_type: None,
        });
        items.insert(
            pos,
            Stmt::Assign {
                target,
                value: None,
                compound: None,
                // Declaration forms always print the colon
                // type (unbounded as `*`).
                ty: Some(dtype),
                declared: true,
            },
        );
        pos += 1;
    }
}

fn is_store_new_activation(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Expr(e) => {
            matches!(&e.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "StoreNewActivationAvm2Item")
        }
        // The converter renders store-new-activation items
        // as empty text (legacy `appendTo` is empty).
        Stmt::Text(text, _) => text.is_empty() || text.contains("§§newactivation"),
        _ => false,
    }
}

fn begin_assign_parts(stmt: &Stmt) -> Option<(String, Option<ExprRef>)> {
    let (target, value) = match stmt {
        Stmt::Assign { target, value, .. } => (target, value.clone()),
        Stmt::Expr(e) => {
            let ExprKind::Assign { target, value, .. } = &e.kind else {
                return None;
            };
            (target, value.clone())
        }
        _ => return None,
    };
    match &target.kind {
        ExprKind::Slot {
            display,
            slot_name_index,
            ..
        } if *slot_name_index >= 0 => Some((display.to_string(), value)),
        ExprKind::Member {
            base: None,
            eval_name: Some(name),
            ..
        } => Some((name.to_string(), value)),
        _ => None,
    }
}

fn get_not_coerced_ir(expr: &ExprRef) -> ExprRef {
    match &expr.kind {
        ExprKind::Coerce { value, .. } | ExprKind::Convert { value, .. } => value.clone(),
        _ => expr.clone(),
    }
}

fn has_prev_reference_ir(
    expr: &ExprRef,
    trait_names: &[String],
    param_names: &[String],
    begin_declared: &[String],
) -> bool {
    fn walk(
        expr: &ExprRef,
        trait_names: &[String],
        param_names: &[String],
        begin_declared: &[String],
        found: &mut bool,
    ) {
        if *found {
            return;
        }
        let name: Option<String> = match &expr.kind {
            ExprKind::Member {
                base: None,
                eval_name,
                ..
            } => eval_name.as_ref().map(ToString::to_string),
            ExprKind::GetLex { raw, .. } => Some(raw.to_string()),
            _ => None,
        };
        if let Some(name) = name
            && trait_names.iter().any(|n| n == &name)
            && !param_names.iter().any(|n| n == &name)
            && !begin_declared.iter().any(|n| n == &name)
        {
            *found = true;
            return;
        }
        match &expr.kind {
            ExprKind::Local { .. } => {}
            ExprKind::As2Function { body, .. } => {
                for s in body {
                    for e in s.direct_exprs() {
                        walk(&e, trait_names, param_names, begin_declared, found);
                    }
                    for sub in s.subs() {
                        for c in sub {
                            for e in c.direct_exprs() {
                                walk(&e, trait_names, param_names, begin_declared, found);
                            }
                        }
                    }
                }
            }
            _ => {
                for child in query::children(expr) {
                    walk(&child, trait_names, param_names, begin_declared, found);
                }
            }
        }
    }
    let mut found = false;
    walk(expr, trait_names, param_names, begin_declared, &mut found);
    found
}

/// Registered declared type for a register:
/// `(present, type)`; absent entries report
/// `(false, None)`, unbounded masters `(true, None)`.
fn registered_ty(declared_registers: &DeclaredRegisters, reg: i32) -> (bool, Option<TypeExpr>) {
    match declared_registers
        .get(usize::try_from(reg).unwrap_or(usize::MAX))
        .and_then(|slot| slot.as_ref())
    {
        Some(decl) => (true, decl.ty.clone()),
        None => (false, None),
    }
}

/// Unites declared local types onto bare set-local/local
/// items (Java `uniteLocalsDeclarationTypes`; list
/// elements and loop init/step elements only, mirroring
/// the legacy walk; declaration-wrapped forms untouched).
pub fn unite_locals_declaration_types_ir(
    items: &mut [Stmt],
    declared_registers: &DeclaredRegisters,
) {
    for stmt in items.iter_mut() {
        match stmt {
            Stmt::AssignLocal {
                reg, ty, declared, ..
            } => {
                let (present, dty) = registered_ty(declared_registers, *reg);
                if !*declared && present {
                    *ty = dty;
                }
            }
            Stmt::Expr(e) => {
                *e = unite_expr_top(e, declared_registers);
            }
            _ => {}
        }
        if let Stmt::For { init, step, .. } = stmt {
            for e in init.iter_mut() {
                *e = unite_expr_top(e, declared_registers);
            }
            for e in step.iter_mut() {
                *e = unite_expr_top(e, declared_registers);
            }
        }
        for sub in stmt.subs_mut() {
            unite_locals_declaration_types_ir(sub, declared_registers);
        }
    }
}

fn unite_expr_top(expr: &ExprRef, declared_registers: &DeclaredRegisters) -> ExprRef {
    match &expr.kind {
        ExprKind::Local {
            reg,
            computed,
            declared_ty,
            ..
        } => {
            if declared_ty.is_some() {
                return expr.clone();
            }
            let (present, dty) = registered_ty(declared_registers, *reg);
            if !present {
                return expr.clone();
            }
            Expr::at(
                ExprKind::Local {
                    reg: *reg,
                    computed: computed.clone(),
                    ty: dty,
                    declared_ty: declared_ty.clone(),
                },
                expr.line,
            )
        }
        ExprKind::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            hide_value,
            declared_ty,
            ..
        } => {
            if declared_ty.is_some() {
                return expr.clone();
            }
            let (present, dty) = registered_ty(declared_registers, *reg);
            if !present {
                return expr.clone();
            }
            Expr::at(
                ExprKind::AssignLocal {
                    reg: *reg,
                    value: value.clone(),
                    compound_op: compound_op.clone(),
                    compound_value: compound_value.clone(),
                    ty: dty,
                    hide_value: *hide_value,
                    declared_ty: declared_ty.clone(),
                },
                expr.line,
            )
        }
        _ => expr.clone(),
    }
}
