// SPDX-License-Identifier: LGPL-3.0-or-later
//! Register-map seeding of
//! `to_graph_target_items` (split for the layout
//! limit).

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::ins_behavior::multiname_to_type::multiname_to_type;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::graph::fast_hasher::{FastHashMap, fast_hash_map};
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::alloc_current;

use super::Avm2Code;
use super::execute::Avm2CodeExecuteExt;

/// Register-map seeding of
/// `to_graph_target_items::Avm2Code::to_graph_target_items`.
pub(super) fn init_local_regs(
    code: &mut Avm2Code,
    abc: &Rc<Abc>,
    method_index: i32,
    used_deobfuscations: &HashSet<String>,
) -> (
    Avm2ConstantPool,
    FastHashMap<i32, ItemId>,
    FastHashMap<i32, ItemId>,
) {
    code.init_to_source();
    let constants = Avm2ConstantPool::new(abc.clone());
    let reg_count = code.get_register_count();
    let mut local_regs: FastHashMap<i32, ItemId> = fast_hash_map();
    // Upstream bug preserved: the Java loop always puts
    // key 0, so one fresh undefined item at key 0 when
    // reg_count > 0 (collapsed to a single insert; the
    // literal loop hangs on garbage register counts).
    if reg_count > 0 {
        let undefined = alloc_current(Box::new(UndefinedAvm2Item::new(None, None)));
        local_regs.insert(0, undefined);
    }
    let mut local_reg_types: FastHashMap<i32, ItemId> = fast_hash_map();
    if let Some(method) = abc
        .methods
        .get(usize::try_from(method_index).unwrap_or(usize::MAX))
    {
        for (i, param_type) in method.params.iter().enumerate() {
            if let Some(type_item) = multiname_to_type(
                &constants,
                used_deobfuscations,
                i32::try_from(*param_type).unwrap_or(0),
            ) {
                let key = i32::try_from(i).unwrap_or(0) + 1;
                local_reg_types.insert(key, type_item);
            }
        }
    }
    (constants, local_regs, local_reg_types)
}
