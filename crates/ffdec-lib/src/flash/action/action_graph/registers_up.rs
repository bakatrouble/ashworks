// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ActionGraph.makeDefineRegistersUp`: hoists
//! register declarations (`var locN = undefined;`)
//! above the containing statement and ensures the
//! `var` keyword lands on the first occurrence.
//!
//! Documented deviations: Java mutates the live
//! item tree through its visitor; the port walks
//! clones for the nested-define scan (define-flag
//! writes on those clones are discarded — the
//! defined-set bookkeeping and hoisted insertions,
//! the observable effects, are preserved). Mutations
//! reachable on owned boxes (top-level item,
//! for-in variable, block-sub items) are applied
//! for real.

use std::collections::HashSet;

use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph_target_item::GraphTargetItem;

use super::super::model::direct_value_action_item::DirectValueActionItem;
use super::super::model::function_action_item::FunctionActionItem;
use super::super::model::store_register_action_item::StoreRegisterActionItem;
use super::super::model::temporary_register::TemporaryRegister;
use super::super::swf4::push::{PushValue, RegisterNumber};

/// Makes define registers up (Java
/// `makeDefineRegistersUp`).
#[allow(
    clippy::implicit_hasher,
    reason = "Java HashSet<Integer> definedRegisters"
)]
pub fn make_define_registers_up(
    list: &mut Vec<Box<dyn GraphTargetItem>>,
    defined_registers: &mut HashSet<i32>,
) {
    let mut i: i64 = 0;
    while i >= 0 && i < i64::try_from(list.len()).unwrap_or(i64::MAX) {
        let index = usize::try_from(i).unwrap_or(0);
        if list[index]
            .as_any()
            .downcast_ref::<TemporaryRegister>()
            .is_some()
        {
            i += 1;
            continue;
        }
        let mut ri: i64 = i;
        make_register_defines_up(list, index, defined_registers, &mut ri);
        i = ri + 1;
    }
}

#[allow(
    clippy::mut_mut,
    reason = "block_subs_mut reborrow through the subs index"
)]
fn make_register_defines_up(
    list: &mut Vec<Box<dyn GraphTargetItem>>,
    index: usize,
    defined_registers: &mut HashSet<i32>,
    ri: &mut i64,
) {
    // For-in header variable (Java visitor special case).
    if let Some(for_in) = list[index]
        .as_any_mut()
        .downcast_mut::<super::super::model::clauses::for_in_action_item::ForInActionItem>(
    ) && let Some(store) = for_in
        .variable_name
        .as_any_mut()
        .downcast_mut::<StoreRegisterActionItem>()
    {
        store.define = defined_registers.insert(store.register.number);
    }
    // Top-level store-register item (Java pre-walk block).
    if let Some(store) = list[index]
        .as_any_mut()
        .downcast_mut::<StoreRegisterActionItem>()
    {
        store.define = !defined_registers.contains(&store.register.number);
        defined_registers.insert(store.register.number);
    }
    let mut seen: Vec<usize> = Vec::new();
    let children = list[index].get_all_sub_items();
    for child in &children {
        visit_register_define(child.as_ref(), list, defined_registers, &mut seen, ri);
    }
    if is_block_item(list[index].as_ref()) {
        let sub_count = block_subs_mut(&mut list[index]).map_or(0, |subs| subs.len());
        for sub_index in 0..sub_count {
            let Some(mut subs) = block_subs_mut(&mut list[index]) else {
                break;
            };
            make_define_registers_up(subs[sub_index], defined_registers);
        }
        for sub_index in 0..sub_count {
            // Phase 1 (subs borrowed): reset define flags and
            // collect hoisted declarations + undefined removals.
            let mut insertions: Vec<RegisterNumber> = Vec::new();
            let mut removals: Vec<usize> = Vec::new();
            {
                let Some(mut subs) = block_subs_mut(&mut list[index]) else {
                    break;
                };
                let sub_list = &mut subs[sub_index];
                for (j_index, item) in sub_list.iter_mut().enumerate() {
                    let found = item
                        .as_any_mut()
                        .downcast_mut::<StoreRegisterActionItem>()
                        .filter(|store| store.define)
                        .map(|store| {
                            store.define = false;
                            (store.register.clone(), is_undefined_value(store.value()))
                        });
                    if let Some((register, remove)) = found {
                        insertions.push(register);
                        if remove {
                            removals.push(j_index);
                        }
                    }
                }
            }
            // Phase 2 (outer list free): removals, then insertions.
            {
                let Some(mut subs) = block_subs_mut(&mut list[index]) else {
                    break;
                };
                let sub_list = &mut subs[sub_index];
                for remove_at in removals.iter().rev() {
                    if *remove_at < sub_list.len() {
                        sub_list.remove(*remove_at);
                    }
                }
            }
            for register in insertions {
                list.insert(
                    usize::try_from(*ri).unwrap_or(list.len()),
                    Box::new(undefined_define(register)),
                );
                *ri += 1;
            }
        }
    }
}

fn is_undefined_value(item: &dyn GraphTargetItem) -> bool {
    item.as_any()
        .downcast_ref::<DirectValueActionItem>()
        .is_some_and(|dv| matches!(dv.value, PushValue::Undefined))
}

fn undefined_define(register: RegisterNumber) -> StoreRegisterActionItem {
    StoreRegisterActionItem::new(
        None,
        None,
        register,
        Box::new(DirectValueActionItem::new_value(PushValue::Undefined)),
        true,
    )
}

/// Visitor walk (Java `visit` body): registers nested
/// defines and hoists declarations. Returns nothing;
/// insertions land in `list` at `ri`.
fn visit_register_define(
    item: &dyn GraphTargetItem,
    list: &mut Vec<Box<dyn GraphTargetItem>>,
    defined_registers: &mut HashSet<i32>,
    seen: &mut Vec<usize>,
    ri: &mut i64,
) {
    let addr = std::ptr::from_ref(item).cast::<()>() as usize;
    if seen.contains(&addr) {
        return;
    }
    seen.push(addr);
    let any = item.as_any();
    if any.downcast_ref::<TemporaryRegister>().is_some() {
        return;
    }
    if let Some(store) = any.downcast_ref::<StoreRegisterActionItem>() {
        let number = store.register.number;
        if defined_registers.insert(number) {
            list.insert(
                usize::try_from(*ri).unwrap_or(list.len()),
                Box::new(undefined_define(store.register.clone())),
            );
            *ri += 1;
        }
    }
    if any.downcast_ref::<FunctionActionItem>().is_some() {
        return;
    }
    if is_block_item(item) {
        return;
    }
    for child in item.get_all_sub_items() {
        visit_register_define(child.as_ref(), list, defined_registers, seen, ri);
    }
}
