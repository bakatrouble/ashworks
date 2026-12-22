// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared dup-chain probe for the TestIncDec4/6/10
//! segments (split from `incdec_dup` for the
//! layout limit).

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;

use super::incdec_local::{output_set_local, set_local_value, unpack_set_local_incdec};

/// Shared dup-chain probe for TestIncDec4/6/10: output[-3]
/// SetTemporary(same temp) hit as (is_increment, inc/dec item, value box).
pub(super) type DupChainHit = (
    bool,
    crate::graph::item_arena::ItemId,
    crate::graph::item_arena::ItemId,
);

pub(super) fn dup_chain_probe(ctx: &InsTranslateCtx) -> Option<DupChainHit> {
    let saved = output_set_local(ctx, 0)?;
    let (is_increment, inner) = unpack_set_local_incdec(&saved)?;
    let inner_rc = crate::graph::unit_arena::must_rc(inner);
    let dup = inner_rc.as_any().downcast_ref::<DuplicateItem>()?;
    let dup_temp = dup.temp_index;
    if ctx.output.len() < 2 {
        return None;
    }
    let push_ds = ctx
        .output
        .get(ctx.output.len() - 2)
        .and_then(|id| {
            crate::graph::item_arena::with_item(*id, |item| {
                item.as_any()
                    .downcast_ref::<PushItem>()
                    .and_then(|push| push.base().value)
            })
            .flatten()
        })
        .and_then(|vid| {
            crate::graph::unit_arena::must_rc(vid)
                .as_any()
                .downcast_ref::<DuplicateSourceItem>()
                .map(|ds| ds.temp_index)
        })?;
    if push_ds != dup_temp || ctx.output.len() < 3 {
        return None;
    }
    let set_temp = {
        {
            {
                ctx.output.get(ctx.output.len() - 3).and_then(|id| {
                    crate::graph::item_arena::current_arena().and_then(|arena| {
                        arena
                            .borrow()
                            .get(*id)
                            .as_any()
                            .downcast_ref::<SetTemporaryItem>()
                            .map(crate::graph::model::set_temporary_item::SetTemporaryItem::arena_copy)
                    })
                })
            }
        }
    }?;
    if set_temp.temp_index != dup_temp {
        return None;
    }
    let temp_value = set_temp.base().value?;
    let inc_item = set_local_value(&saved)?;
    Some((is_increment, inc_item, temp_value))
}
