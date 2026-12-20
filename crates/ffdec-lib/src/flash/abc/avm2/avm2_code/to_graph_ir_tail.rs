// SPDX-License-Identifier: LGPL-3.0-or-later
//! Script package grouping and trailing trims for the
//! IR `toGraphTargetItems` tail (`to_graph_ir_finish.rs`):
//! package grouping segment, trailing ReturnVoid/
//! ReturnValue trims, and `moveSuperOutOfEarlyReturn`.

use ash_abc_core::structured::Trait;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::is_slot_const_trait;
use crate::flash::abc::types::traits::trait_convert::{
    TRAIT_INSTANCE_INITIALIZER, TRAIT_SCRIPT_INITIALIZER,
};
use crate::ir::query;
use crate::ir::{ExprKind, ExprRef, Stmt};

/// Script package grouping segment.
pub(super) fn group_script_packages(
    list: &mut Vec<Stmt>,
    constants: &Avm2ConstantPool,
    init_traits: Option<&[Trait]>,
) {
    let mut current_pkg_index: Option<usize> = None;
    let mut i = 0usize;
    while i < list.len() {
        let trait_stmt = match &list[i] {
            Stmt::TraitSlotConst { trait_, .. } => Some(trait_.clone()),
            _ => None,
        };
        if let Some(trait_) = trait_stmt {
            let trait_name_index = i32::try_from(trait_.name).unwrap_or(0);
            let ns_kind = constants.multiname_simple_namespace_kind(trait_name_index);
            let is_package = ns_kind == crate::flash::abc::avm2::avm2_constant_pool::KIND_PACKAGE
                || ns_kind == crate::flash::abc::avm2::avm2_constant_pool::KIND_PACKAGE_INTERNAL;
            if is_package {
                let new_pkg_name: std::rc::Rc<str> = std::rc::Rc::from(
                    constants
                        .multiname_simple_namespace_name(trait_name_index)
                        .map_or_else(String::new, |chain| chain.to_raw_string())
                        .as_str(),
                );
                let same_as_current = current_pkg_index.is_some_and(|pkg_index| {
                    matches!(&list[pkg_index], Stmt::Package { name, .. } if name == &new_pkg_name)
                });
                if current_pkg_index.is_none() || !same_as_current {
                    let taken = list.remove(i);
                    list.insert(
                        i,
                        Stmt::Package {
                            name: new_pkg_name,
                            body: vec![taken],
                        },
                    );
                    current_pkg_index = Some(i);
                } else if let Some(pkg_index) = current_pkg_index {
                    let taken = list.remove(i);
                    if let Stmt::Package { body, .. } = &mut list[pkg_index] {
                        body.push(taken);
                    }
                    continue;
                }
                i += 1;
                continue;
            }
        }
        if let Some(pkg_index) = current_pkg_index {
            let current_pkg_name: String = match &list[pkg_index] {
                Stmt::Package { name, .. } => name.to_string(),
                _ => String::new(),
            };
            let inside = !references_other_package_trait(
                &list[i],
                constants,
                init_traits,
                &current_pkg_name,
            );
            if inside {
                let taken = list.remove(i);
                if let Stmt::Package { body, .. } = &mut list[pkg_index] {
                    body.push(taken);
                }
                continue;
            }
            current_pkg_index = None;
        }
        i += 1;
    }
}

/// Whether a statement references a global slot trait
/// from another package (or private).
fn references_other_package_trait(
    stmt: &Stmt,
    constants: &Avm2ConstantPool,
    init_traits: Option<&[Trait]>,
    current_pkg_name: &str,
) -> bool {
    fn scan_expr(
        expr: &ExprRef,
        constants: &Avm2ConstantPool,
        init_traits: Option<&[Trait]>,
        current_pkg_name: &str,
        found: &mut bool,
    ) {
        if *found {
            return;
        }
        if let ExprKind::Slot {
            slot_object: Some(object),
            slot_index,
            ..
        } = &expr.kind
            && matches!(object.kind, ExprKind::Global)
            && let Some(traits) = init_traits
        {
            for trait_ in traits {
                if is_slot_const_trait(trait_)
                    && i32::try_from(trait_.slot_or_disp).unwrap_or(-1) == *slot_index
                {
                    let name_index = i32::try_from(trait_.name).unwrap_or(0);
                    let ns_kind = constants.multiname_simple_namespace_kind(name_index);
                    let raw_ns_name = constants
                        .multiname_simple_namespace_name(name_index)
                        .map_or_else(String::new, |chain| chain.to_raw_string());
                    if (ns_kind
                        == crate::flash::abc::avm2::avm2_constant_pool::KIND_PACKAGE_INTERNAL
                        && raw_ns_name != current_pkg_name)
                        || ns_kind == crate::flash::abc::avm2::avm2_constant_pool::KIND_PRIVATE
                    {
                        *found = true;
                        return;
                    }
                }
            }
        }
        for child in query::children(expr) {
            scan_expr(&child, constants, init_traits, current_pkg_name, found);
        }
    }
    fn scan_stmt(
        stmt: &Stmt,
        constants: &Avm2ConstantPool,
        init_traits: Option<&[Trait]>,
        current_pkg_name: &str,
        found: &mut bool,
    ) {
        for e in stmt.direct_exprs() {
            scan_expr(&e, constants, init_traits, current_pkg_name, found);
        }
        for sub in stmt.subs() {
            for s in sub {
                scan_stmt(s, constants, init_traits, current_pkg_name, found);
            }
        }
    }
    let mut found = false;
    scan_stmt(stmt, constants, init_traits, current_pkg_name, &mut found);
    found
}

/// Trailing trims of `toGraphTargetItems` (Java lines
/// 2973-2999) over IR statements.
pub fn apply_trailing_trims_ir(list: &mut Vec<Stmt>, initializer_type: i32) {
    let mut last_pos = list.len().saturating_sub(1);
    if matches!(list.get(last_pos), Some(Stmt::ScriptEnd(_))) {
        last_pos = last_pos.saturating_sub(1);
    }
    if matches!(list.get(last_pos), Some(Stmt::Return(None))) {
        list.remove(last_pos);
    }
    if initializer_type == TRAIT_INSTANCE_INITIALIZER {
        move_super_out_of_early_return_ir(list);
    }
    if initializer_type == TRAIT_SCRIPT_INITIALIZER
        && let Some(Stmt::Return(Some(value))) = list.get(last_pos).cloned()
    {
        if matches!(value.kind, ExprKind::Local { .. }) {
            list.remove(last_pos);
        } else {
            list[last_pos] = Stmt::Expr(value);
        }
    }
}

/// Moves the code after an early return of a
/// constructor into the negated condition when
/// `super()` follows it (Java
/// `moveSuperOutOfEarlyReturn`).
pub fn move_super_out_of_early_return_ir(list: &mut Vec<Stmt>) {
    let mut super_pos: i32 = -1;
    for (i, item) in list.iter().enumerate() {
        if matches!(item, Stmt::Expr(e) if matches!(e.kind, ExprKind::SuperConstruct { .. })) {
            super_pos = i32::try_from(i).unwrap_or(i32::MAX);
            break;
        }
    }
    let super_usize = usize::try_from(super_pos).unwrap_or(0);
    for i in 0..super_usize.min(list.len()) {
        let Stmt::If { cond, .. } = &list[i] else {
            continue;
        };
        let Stmt::If { then_, els, .. } = &list[i] else {
            continue;
        };
        if !(els.is_empty() && then_.len() == 1 && matches!(then_[0], Stmt::Return(None))) {
            continue;
        }
        let inverted = query::invert(cond);
        let mut rest: Vec<Stmt> = list.split_off(i + 1);
        list.remove(i);
        move_super_out_of_early_return_ir(&mut rest);
        list.push(Stmt::If {
            cond: inverted,
            then_: rest,
            els: Vec::new(),
            decision_part: None,
            on_true_part: None,
            on_false_part: None,
        });
        return;
    }
}
