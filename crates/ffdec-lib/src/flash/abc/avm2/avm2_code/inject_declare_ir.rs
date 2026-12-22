// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR port of `handleDeclareReg` (`AVM2Code.java`
//! 2209-2391, legacy port in `declarations.rs`): declared
//! register type inference/refinement over IR assignment
//! snapshots, producing declaration-wrapped statements or
//! expressions for the inject walk (`inject_ir.rs`).
//!
//! Legacy `DeclarationAvm2Item` state (type + flags) ports
//! as `DeclaredReg`; the declaration back-link on set-type
//! items has no IR counterpart (wrapping replaces the item
//! in the list, as in the legacy port's snapshot model).

use std::rc::Rc;

use crate::graph::fast_hasher::FastBuildHasher;
use crate::ir::query;
use crate::ir::{Expr, ExprKind, ExprRef, Lit, Stmt, TypeExpr};
use std::collections::hash_map::Entry;

/// Master declared-register state (Java
/// `DeclarationAVM2Item` registry entry).
#[derive(Debug, Clone)]
pub struct DeclaredReg {
    /// Declared type (`None` = unbounded, Java
    /// `TypeItem.UNBOUNDED`).
    pub ty: Option<TypeExpr>,
    /// Null-type flag (Java `typeIsNull`).
    pub is_null: bool,
    /// Undefined-type flag (Java `typeIsUndefined`).
    pub is_undefined: bool,
    /// Numeric-default flag (Java `typeIsNumericDefault`).
    pub is_numeric_default: bool,
}

/// Declared registers by index, sparse: Java's
/// registry is a map (`localRegs`), so a garbage setlocal
/// operand near 2^30 must not size a dense table — entries
/// exist only for registers actually declared.
pub type DeclaredRegisters = std::collections::HashMap<i32, DeclaredReg, FastBuildHasher>;

/// Assignment snapshot for declare-reg inference.
#[derive(Debug, Clone)]
pub enum DeclAssign {
    /// Statement-level set-local.
    AssignLocalStmt {
        /// Register index.
        reg: i32,
        /// Assigned value.
        value: Option<ExprRef>,
        /// Compound operator text.
        compound_op: Option<Rc<str>>,
        /// Compound value.
        compound_value: Option<ExprRef>,
        /// Declared type.
        ty: Option<TypeExpr>,
        /// Hide-value flag.
        hide_value: bool,
    },
    /// Expression-level set-local.
    AssignLocalExpr {
        /// Register index.
        reg: i32,
        /// Assigned value.
        value: Option<ExprRef>,
        /// Compound operator text.
        compound_op: Option<Rc<str>>,
        /// Compound value.
        compound_value: Option<ExprRef>,
        /// Declared type.
        ty: Option<TypeExpr>,
        /// Hide-value flag.
        hide_value: bool,
    },
    /// Statement-level set-slot/set-property.
    AssignStmt {
        /// Target expression.
        target: ExprRef,
        /// Assigned value.
        value: Option<ExprRef>,
        /// Declared type.
        ty: Option<TypeExpr>,
    },
    /// Expression-level set-slot/set-property.
    AssignExpr {
        /// Target expression.
        target: ExprRef,
        /// Assigned value.
        value: Option<ExprRef>,
        /// Declared type.
        ty: Option<TypeExpr>,
    },
    /// Local register read (for-in object).
    LocalReg {
        /// Register index.
        reg: i32,
        /// Declared type.
        ty: Option<TypeExpr>,
    },
    /// Slot read (for-in object).
    GetSlot {
        /// Slot type.
        ty: Option<TypeExpr>,
    },
    /// Post/pre-increment expression (type from return type).
    PostInc {
        /// The increment expression.
        expr: ExprRef,
    },
}

impl DeclAssign {
    /// Plain assigned value (Java `set_value_clone`).
    #[must_use]
    pub fn value(&self) -> Option<ExprRef> {
        match self {
            Self::AssignLocalStmt { value, .. }
            | Self::AssignLocalExpr { value, .. }
            | Self::AssignStmt { value, .. }
            | Self::AssignExpr { value, .. } => value.clone(),
            Self::LocalReg { .. } | Self::GetSlot { .. } | Self::PostInc { .. } => None,
        }
    }

    fn is_local_reg(&self) -> bool {
        matches!(self, Self::LocalReg { .. })
    }

    fn is_get_slot(&self) -> bool {
        matches!(self, Self::GetSlot { .. })
    }
}

/// Wrapped declaration result.
#[derive(Debug, Clone)]
pub enum DeclWrapped {
    /// Statement form (replace/insert in a statement list).
    Stmt(Stmt),
    /// Expression form (replace/insert in an expression list).
    Expr(ExprRef),
}

/// Unbounded declared type as an expression `TypeExpr`
/// (`*` distinguishable from not-declared `None`).
#[must_use]
pub fn declared_ty(ty: Option<&TypeExpr>) -> TypeExpr {
    ty.cloned().unwrap_or_else(|| TypeExpr::new("*"))
}

/// Return type of an expression as `TypeExpr` (`None` =
/// unbounded; unknown return types keep their marker name
/// for the inference branches that consult them).
fn return_ty(expr: &ExprRef) -> Option<TypeExpr> {
    let name = query::return_type_name(expr)?;
    Some(TypeExpr {
        name: Rc::from(name.as_str()),
        is_type_item: query::return_type_is_type_item(expr),
        key: query::return_type_key(expr),
    })
}

fn is_unknown_ty(ty: Option<&TypeExpr>) -> bool {
    ty.is_some_and(|t| t.as_str().contains("--UNKNOWN--"))
}

fn ty_is_null_chain(ty: Option<&TypeExpr>) -> bool {
    ty.is_some_and(|t| t.as_str() == "null")
}

/// Handles declaration of a register (Java
/// `handleDeclareReg`): infers/refines the declared type
/// and wraps the assignment when newly declared.
/// Returns the wrapped form (when applicable) and whether
/// this call declared the register.
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub fn handle_declare_reg_ir(
    minreg: i32,
    assignment: &DeclAssign,
    declared_registers: &mut DeclaredRegisters,
    reg: i32,
) -> (Option<DeclWrapped>, bool) {
    // Do not add declarations for reserved registers.
    if reg < minreg {
        return (None, false);
    }
    let is_local_reg = assignment.is_local_reg();
    let is_get_slot = assignment.is_get_slot();
    let value = assignment.value();

    let mut vtype: Option<TypeExpr> = if matches!(assignment, DeclAssign::PostInc { .. }) {
        match assignment {
            DeclAssign::PostInc { expr } => {
                // Legacy inc/dec return type is the object's
                // type (param/local types from translate); the
                // IR operand carries none, so fall back to the
                // existing declaration instead of unbounded-ing
                // it (elision regression guard).
                let returned = return_ty(expr);
                if returned.is_some() {
                    returned
                } else {
                    declared_registers
                        .get(&reg)
                        .and_then(|decl| decl.ty.clone())
                }
            }
            _ => unreachable!(),
        }
    } else if let Some(v) = &value
        && let ExprKind::Convert { ty, .. } | ExprKind::Coerce { ty, .. } = &v.kind
    {
        Some(ty.clone())
    } else if is_local_reg {
        match assignment {
            DeclAssign::LocalReg { ty, .. } => ty.clone(),
            _ => unreachable!(),
        }
    } else if is_get_slot {
        match assignment {
            DeclAssign::GetSlot { ty } => ty.clone(),
            _ => unreachable!(),
        }
    } else if let Some(value_item) = &value {
        if query::is_simple(value_item)
            || matches!(value_item.kind, ExprKind::GetLex { .. })
            || matches!(value_item.kind, ExprKind::Local { .. })
        {
            return_ty(value_item)
        } else {
            let returned = return_ty(value_item);
            if is_unknown_ty(returned.as_ref()) {
                None
            } else {
                returned
            }
        }
    } else {
        None
    };

    let mut is_null = false;
    if ty_is_null_chain(vtype.as_ref()) {
        vtype = None;
        is_null = true;
    }

    // ASC2 declares a typed local without initializer as
    // pushundefined; setlocal, and so is an untyped var x;.
    // Only a coerce in the next assignment tells the type.
    let is_undefined = !is_local_reg
        && !is_get_slot
        && value
            .as_ref()
            .is_some_and(|v| matches!(v.kind, ExprKind::Lit(Lit::Undefined)));
    let is_coerced = is_local_reg
        || value
            .as_ref()
            .is_some_and(|v| matches!(v.kind, ExprKind::Convert { .. } | ExprKind::Coerce { .. }));
    // var cv:uint; is pushbyte 0; setlocal, typed int,
    // then each assignment converts to uint.
    let is_numeric_default = !is_local_reg
        && !is_get_slot
        && value.as_ref().is_some_and(|v| {
            matches!(&v.kind, ExprKind::Lit(Lit::Int(0, _, _)))
                || matches!(&v.kind, ExprKind::Lit(Lit::Number(n)) if n.is_nan())
        });

    // First declaration vs refinement of an existing one
    // (sparse registry entry API; no dense slot resize).
    match declared_registers.entry(reg) {
        Entry::Vacant(slot) => {
            let master = DeclaredReg {
                ty: vtype,
                is_null,
                is_undefined,
                is_numeric_default,
            };
            let wrapped = wrap_assignment(assignment, master.ty.as_ref());
            slot.insert(master);
            (Some(wrapped), true)
        }
        Entry::Occupied(slot) => {
            // Existing declaration: refine its type/flags.
            let master = slot.into_mut();
            if master.is_numeric_default && !is_numeric_default {
                master.is_numeric_default = false;
                if is_coerced
                    && vtype
                        .as_ref()
                        .is_some_and(|t| ["int", "uint", "Number"].contains(&t.as_str()))
                {
                    master.ty.clone_from(&vtype);
                }
            }
            if master.is_undefined {
                if !is_undefined {
                    master.is_undefined = false;
                    master.ty = if is_coerced { vtype.clone() } else { None };
                }
            } else if master.is_null {
                master.ty.clone_from(&vtype);
                master.is_null = is_null;
            } else if master.ty.is_none() {
                // empty (already unbounded)
            } else if master.ty != vtype {
                master.ty = None;
            }
            (Some(wrap_assignment(assignment, master.ty.as_ref())), false)
        }
    }
}

/// Builds the declaration-wrapped form for an assignment
/// under master type `master_ty` (`None` = unbounded).
/// `show_value` controls value visibility for statement
/// forms (nested copies hide it at the call site).
fn wrap_assignment(assignment: &DeclAssign, master_ty: Option<&TypeExpr>) -> DeclWrapped {
    let dtype = declared_ty(master_ty);
    match assignment {
        DeclAssign::AssignLocalStmt {
            reg,
            value,
            compound_op,
            compound_value,
            ty: _,
            hide_value,
        } => DeclWrapped::Stmt(Stmt::AssignLocal {
            reg: *reg,
            value: value.clone(),
            compound_op: compound_op.clone(),
            compound_value: compound_value.clone(),
            // Statement declaration forms always print the
            // colon type (unbounded as `*`).
            ty: Some(dtype.clone()),
            hide_value: *hide_value,
            declared: true,
        }),
        DeclAssign::AssignLocalExpr {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            hide_value,
        } => DeclWrapped::Expr(Expr::new(ExprKind::AssignLocal {
            reg: *reg,
            value: value.clone(),
            compound_op: compound_op.clone(),
            compound_value: compound_value.clone(),
            ty: ty.clone(),
            hide_value: *hide_value,
            declared_ty: Some(dtype),
        })),
        DeclAssign::AssignStmt {
            target,
            value,
            ty: _,
        } => DeclWrapped::Stmt(Stmt::Assign {
            target: target.clone(),
            value: value.clone(),
            compound: None,
            ty: Some(dtype.clone()),
            declared: true,
        }),
        DeclAssign::AssignExpr { target, value, ty } => {
            DeclWrapped::Expr(Expr::new(ExprKind::Assign {
                target: target.clone(),
                value: value.clone(),
                compound: None,
                ty: ty.clone(),
                declared_ty: Some(dtype),
                init_property: false,
            }))
        }
        DeclAssign::LocalReg { reg, .. } => DeclWrapped::Expr(Expr::new(ExprKind::Local {
            reg: *reg,
            computed: None,
            ty: None,
            declared_ty: Some(dtype),
        })),
        DeclAssign::GetSlot { .. } => DeclWrapped::Expr(Expr::new(ExprKind::Slot {
            display: Rc::from(""),
            slot_index: -1,
            slot_name_index: -1,
            scope: None,
            slot_object: None,
            ty: None,
            declared_ty: Some(dtype),
        })),
        DeclAssign::PostInc { expr } => DeclWrapped::Expr(expr.clone()),
    }
}
