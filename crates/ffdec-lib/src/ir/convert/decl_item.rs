// SPDX-License-Identifier: LGPL-3.0-or-later
//! Script-level declaration item conversion to `Stmt::Decl`
//! tokens (no GraphTextWriter capture).

use crate::flash::abc::avm2::model::package_avm2_item::PackageAvm2Item;
use crate::flash::abc::avm2::model::trait_slot_const_avm2_item::TraitSlotConstAvm2Item;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::traits::trait_convert::decl_tokens::items::slot_const_item_tokens;
use crate::graph::graph_target_item::GraphTargetItem;

use super::ConvertCtx;

pub(super) fn decl_item_tokens(
    ctx: &mut ConvertCtx<'_>,
    item: &dyn GraphTargetItem,
) -> Option<genco_as3::Tokens> {
    let any = item.as_any();
    if let Some(slot) = any.downcast_ref::<TraitSlotConstAvm2Item>() {
        let empty_index;
        let indexing = if let Some(index) = &ctx.ld().abc_index {
            index.as_ref()
        } else {
            empty_index = AbcIndexing::new();
            &empty_index
        };
        return Some(slot_const_item_tokens(slot, ctx.ld(), indexing));
    }
    if let Some(pkg) = any.downcast_ref::<PackageAvm2Item>() {
        let mut body = genco_as3::Tokens::new();
        let mut first = true;
        for child in &pkg.items {
            if let Some(tokens) = decl_item_tokens(ctx, child.as_ref()) {
                if !first {
                    body.push();
                }
                first = false;
                body.append(tokens);
            }
        }
        let name = pkg.get_package_name();
        return Some(genco_as3::helpers::PackageItem::tokens(name, &[], &body));
    }
    None
}
