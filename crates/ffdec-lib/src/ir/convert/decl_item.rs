// SPDX-License-Identifier: LGPL-3.0-or-later
//! Script-level declaration item conversion to IR
//! statements (`TraitSlotConst` / `Package`).

use std::rc::Rc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::package_avm2_item::PackageAvm2Item;
use crate::flash::abc::avm2::model::trait_slot_const_avm2_item::TraitSlotConstAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;

use super::stmt::convert_list;
use super::{ConvertCtx, convert_expr};

/// Whether a static slot trait is the hidden `_skinParts`
/// marker (mirrors the decl-token visibility gate).
fn is_hidden_skin_part(ctx: &ConvertCtx<'_>, slot: &TraitSlotConstAvm2Item) -> bool {
    if !slot.is_static || slot.trait_.tag() != 0 {
        return false;
    }
    let Some(abc) = &ctx.ld().abc else {
        return false;
    };
    let pool = Avm2ConstantPool::new(abc.clone());
    let name_index = i32::try_from(slot.trait_.name).unwrap_or(0);
    pool.multiname_get_name(
        name_index,
        &std::collections::HashSet::new(),
        &[],
        true,
        true,
    ) == "_skinParts"
        && pool.multiname_simple_namespace_kind(name_index) == 5
}

pub(super) fn decl_item_stmts(
    ctx: &mut ConvertCtx<'_>,
    item: &dyn GraphTargetItem,
) -> Option<Vec<crate::ir::Stmt>> {
    let any = item.as_any();
    if let Some(slot) = any.downcast_ref::<TraitSlotConstAvm2Item>() {
        if is_hidden_skin_part(ctx, slot) {
            return Some(Vec::new());
        }
        let value = slot
            .assigned_value
            .as_ref()
            .map(|value| convert_expr(ctx, value.as_ref()));
        return Some(vec![crate::ir::Stmt::TraitSlotConst {
            trait_: slot.trait_.clone(),
            value,
            is_static: slot.is_static,
            script_index: slot.script_index,
            class_index: slot.class_index,
            initializer: slot.initializer,
            method_index: slot.method_index,
            trait_index: slot.trait_index,
            fqn_snapshot: None,
        }]);
    }
    if let Some(pkg) = any.downcast_ref::<PackageAvm2Item>() {
        return Some(vec![crate::ir::Stmt::Package {
            name: Rc::from(pkg.get_package_name()),
            body: convert_list(ctx, &pkg.items),
        }]);
    }
    None
}
