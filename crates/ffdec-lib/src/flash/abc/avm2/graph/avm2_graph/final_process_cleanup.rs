// SPDX-License-Identifier: LGPL-3.0-or-later
//! `finalProcess` middle segments of `AVM2Graph`:
//! HasNext-if to for-in/for-each conversion and the
//! With/SetLocal/return-throw cleanup passes.
//! Java identity comparisons port as structural
//! equality where ownership forces clones
//! (documented deviation, cf. `check_enumeration`).

use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
use crate::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
use crate::flash::abc::avm2::model::in_avm2_item::InAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item;
use crate::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::throw_avm2_item::ThrowAvm2Item;
use crate::flash::abc::avm2::model::with_avm2_item::WithAvm2Item;
use crate::flash::abc::avm2::model::with_end_avm2_item::WithEndAvm2Item;
use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::loop_::Loop;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::not_item::NotItem;

use super::Avm2Graph;

/// Item list (Java `List<GraphTargetItem>`).
type ItemVec = Vec<Box<dyn GraphTargetItem>>;
use super::check_enumeration::clone_or_any;
use super::check_enumeration_helpers::set_type_value;
use super::final_hooks::set_type_object_full;

/// Java `isIntegerOrPopInteger` (the PushItem branch
/// is commented out upstream and not ported).
fn is_integer_or_pop_integer(item: &dyn GraphTargetItem) -> bool {
    item.as_any()
        .downcast_ref::<IntegerValueAvm2Item>()
        .is_some()
}

/// Base value of a return/throw item as a local reg
/// (Java `.value instanceof LocalRegAVM2Item`).
fn value_local_reg(item: &dyn GraphTargetItem) -> Option<i32> {
    item.base()
        .value
        .as_deref()
        .and_then(|value| value.as_any().downcast_ref::<LocalRegAvm2Item>())
        .map(|local| local.reg_index)
}

impl Avm2Graph {
    /// Java `finalProcess` HasNext-if segment:
    /// converts `if (hasNext)` bodies starting with a
    /// nextvalue/nextname assignment into for-in /
    /// for-each-in items. Deviation: upstream drains
    /// the list tail (negated form) before checking
    /// whether a replacement applies, losing those
    /// items when it does not; the port checks the
    /// candidate first and only mutates on replacement.
    #[allow(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "faithful port of the Java HasNext-if conversion segment"
    )]
    pub(super) fn final_process_has_next_ifs(&self, list: &mut Vec<Box<dyn GraphTargetItem>>) {
        let mut i = 0;
        while i < list.len() {
            let Some(if_item) = list[i].as_any().downcast_ref::<IfItem>().cloned() else {
                i += 1;
                continue;
            };
            let plain_hn = if_item
                .expression
                .as_any()
                .downcast_ref::<HasNextAvm2Item>()
                .cloned();
            let negated_hn = if plain_hn.is_none() {
                if_item
                    .expression
                    .as_any()
                    .downcast_ref::<NotItem>()
                    .and_then(|not_item| {
                        not_item
                            .get_original()
                            .and_then(|orig| orig.as_any().downcast_ref::<HasNextAvm2Item>())
                            .cloned()
                    })
            } else {
                None
            };
            let (Some(hnt), negated) = (plain_hn.xor(negated_hn.clone()), negated_hn.is_some())
            else {
                i += 1;
                continue;
            };
            let _ = self;
            // Candidate first body item (Java drains the
            // negated tail before this check; see doc).
            let candidate: Option<Box<dyn GraphTargetItem>> = if negated {
                if_item
                    .on_false
                    .first()
                    .map(|item| item.clone_box())
                    .or_else(|| list.get(i + 1).map(|item| item.clone_box()))
            } else {
                if_item.on_true.first().map(|item| item.clone_box())
            };
            let Some(candidate) = candidate else {
                i += 1;
                continue;
            };
            let Some(candidate_value) =
                (crate::flash::abc::avm2::model::set_type_avm2_item::is_set_type_item(
                    candidate.as_ref(),
                ))
                .then(|| set_type_value(candidate.as_ref()).map(GraphTargetItem::get_not_coerced))
                .flatten()
            else {
                i += 1;
                continue;
            };
            let is_value = candidate_value
                .as_any()
                .downcast_ref::<crate::flash::abc::avm2::model::next_value_avm2_item::NextValueAvm2Item>()
                .is_some();
            let is_name = candidate_value
                .as_any()
                .downcast_ref::<crate::flash::abc::avm2::model::next_name_avm2_item::NextNameAvm2Item>()
                .is_some();
            if !is_value && !is_name {
                i += 1;
                continue;
            }
            // Replacement applies: perform the Java
            // mutations (body construction + tail drain).
            let (mut body, nextbody): (ItemVec, ItemVec) = if negated {
                let mut body: Vec<Box<dyn GraphTargetItem>> = if_item
                    .on_false
                    .iter()
                    .map(|item| item.clone_box())
                    .collect();
                while list.len() > i + 1 {
                    body.push(list.remove(i + 1));
                }
                (
                    body,
                    if_item
                        .on_true
                        .iter()
                        .map(|item| item.clone_box())
                        .collect(),
                )
            } else {
                (
                    if_item
                        .on_true
                        .iter()
                        .map(|item| item.clone_box())
                        .collect(),
                    if_item
                        .on_false
                        .iter()
                        .map(|item| item.clone_box())
                        .collect(),
                )
            };
            let sti = body.remove(0);
            let in_item = InAvm2Item::new(
                None,
                None,
                set_type_object_full(sti.as_ref()),
                clone_or_any(hnt.obj.as_deref()),
            );
            let repl: Box<dyn GraphTargetItem> = if is_value {
                Box::new(ForEachInAvm2Item::new_with_src(
                    if_item.base().src.clone(),
                    if_item.base().line_start_item.clone(),
                    Loop::new(0, None, None),
                    Box::new(in_item),
                    Some(body),
                ))
            } else {
                Box::new(ForInAvm2Item::new_with_src(
                    if_item.base().src.clone(),
                    if_item.base().line_start_item.clone(),
                    Loop::new(0, None, None),
                    Box::new(in_item),
                    Some(body),
                ))
            };
            list[i] = repl;
            for (offset, item) in nextbody.into_iter().enumerate() {
                list.insert(i + 1 + offset, item);
            }
            i += 1;
        }
    }

    /// Java `finalProcess` With/SetLocal cleanup
    /// segment: unused with-scope replacement,
    /// finally-exception setlocal removal, and
    /// setlocal folding into following
    /// return/throw (over integer pushes), plus
    /// integer-push stripping before exits.
    #[allow(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "faithful port of the Java cleanup segment; item indexing mirrors the Java loop guards"
    )]
    pub(super) fn final_process_cleanup(
        &self,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        local_data: &mut FinalProcessLocalData,
    ) {
        let mut i = 0;
        while i < list.len() {
            // With scope replacement.
            if let Some(with_item) = list[i].as_any().downcast_ref::<WithAvm2Item>()
                && let Some(set_local) = with_item.scope.as_any().downcast_ref::<SetLocalAvm2Item>()
            {
                let address = match set_local.base().src.as_ref() {
                    Some(src) => src.get_address(),
                    None => 0,
                };
                let set_local_ip = self.code.borrow().adr2pos(address).unwrap_or(-1);
                if local_data.get_register_usage(set_local_ip).is_empty() {
                    let scope_value = set_local.get_value().map(GraphTargetItem::clone_box);
                    if let Some(scope_value) = scope_value {
                        // Java assigns the same scope
                        // value object to both the with
                        // and its matching with-end;
                        // identity ports as structural
                        // equality over clones here.
                        let scope_snapshot = with_item.scope.clone_box();
                        let mut j = i + 1;
                        while j < list.len() {
                            if let Some(with_end) =
                                list[j].as_any_mut().downcast_mut::<WithEndAvm2Item>()
                                && objects_value_equals(
                                    with_end.scope.as_ref(),
                                    scope_snapshot.as_ref(),
                                )
                            {
                                with_end.scope = scope_value.clone_box();
                            }
                            j += 1;
                        }
                        if let Some(with_mut) = list[i].as_any_mut().downcast_mut::<WithAvm2Item>()
                        {
                            with_mut.scope = scope_value.clone_box();
                        }
                    }
                }
            }

            // SetLocal folds.
            if let Some(set_local) = list[i].as_any().downcast_ref::<SetLocalAvm2Item>() {
                let reg_index = set_local.reg_index;
                let set_local_value = set_local.get_value().map(GraphTargetItem::clone_box);
                let address = match set_local.base().src.as_ref() {
                    Some(src) => src.get_address(),
                    None => 0,
                };
                let set_local_ip = self.code.borrow().adr2pos(address).unwrap_or(-1);
                let usages = local_data.get_register_usage(set_local_ip);
                let is_finally_exception = set_local_value.as_deref().is_some_and(|value| {
                    value
                        .get_not_coerced()
                        .as_any()
                        .downcast_ref::<ExceptionAvm2Item>()
                        .is_some_and(|ea| {
                            ea.exception.variable_name == 0
                                && ea.exception.type_name == 0
                                && !ea.catch_all
                        })
                });
                if is_finally_exception {
                    list.remove(i);
                    local_data.temporary_registers.insert(reg_index);
                    continue;
                }
                if let Some(value) = set_local_value {
                    let mut consumed = false;
                    if i + 1 < list.len() {
                        let next_is_return = list[i + 1]
                            .as_any()
                            .downcast_ref::<ReturnValueAvm2Item>()
                            .is_some()
                            && value_local_reg(list[i + 1].as_ref()) == Some(reg_index);
                        let next_is_throw = list[i + 1]
                            .as_any()
                            .downcast_ref::<ThrowAvm2Item>()
                            .is_some()
                            && value_local_reg(list[i + 1].as_ref()) == Some(reg_index);
                        if next_is_return || next_is_throw {
                            list[i + 1].base_mut().value =
                                Some(std::rc::Rc::from(value.clone_box()));
                            list.remove(i);
                            consumed = true;
                        }
                    }
                    if consumed {
                        continue;
                    }
                    // Integer pushes before return/throw
                    // (try-finally stacks every return).
                    let mut num_pushes = 0usize;
                    while i + 1 + num_pushes < list.len()
                        && is_integer_or_pop_integer(list[i + 1 + num_pushes].as_ref())
                    {
                        num_pushes += 1;
                    }
                    if num_pushes > 0 {
                        if i + 1 + num_pushes < list.len() {
                            let target = &list[i + 1 + num_pushes];
                            let target_is_return = target
                                .as_any()
                                .downcast_ref::<ReturnValueAvm2Item>()
                                .is_some()
                                && value_local_reg(target.as_ref()) == Some(reg_index);
                            let target_is_throw =
                                target.as_any().downcast_ref::<ThrowAvm2Item>().is_some()
                                    && value_local_reg(target.as_ref()) == Some(reg_index);
                            if target_is_return || target_is_throw {
                                let target_index = i + 1 + num_pushes;
                                list[target_index].base_mut().value =
                                    Some(std::rc::Rc::from(value.clone_box()));
                                for _ in 0..num_pushes {
                                    list.remove(i + 1);
                                }
                                list.remove(i);
                                continue;
                            }
                        } else if usages.is_empty() {
                            for _ in 0..num_pushes {
                                list.remove(i + 1);
                            }
                            list.remove(i);
                            continue;
                        }
                    }
                }
            }

            // Integer pushes before continue/break/
            // returnvoid (try-finally stacks).
            let is_exit_step = list[i].as_any().downcast_ref::<ContinueItem>().is_some()
                || list[i].as_any().downcast_ref::<BreakItem>().is_some()
                || list[i]
                    .as_any()
                    .downcast_ref::<ReturnVoidAvm2Item>()
                    .is_some();
            if is_exit_step {
                let mut j = i;
                while j > 0 {
                    j -= 1;
                    if is_integer_or_pop_integer(list[j].as_ref()) {
                        list.remove(j);
                        i -= 1;
                    } else {
                        break;
                    }
                }
            }
            i += 1;
        }
    }
}
