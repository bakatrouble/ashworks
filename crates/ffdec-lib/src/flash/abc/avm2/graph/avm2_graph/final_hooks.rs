// SPDX-License-Identifier: LGPL-3.0-or-later
//! Small final-process hooks of `AVM2Graph`
//! (`processOther`, `getPrintedChildren`,
//! `finalProcessAfter`, `getFinalData`,
//! `backupWalkedLocalData`/`restoreWalkedLocalData`,
//! `prepareBranchLocalData`). The `finalProcess`
//! body lives in `final_process` submodules.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::flash::abc::avm2::model::set_super_avm2_item::SetSuperAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::flash::base_local_data::BaseLocalData;
use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::scope_stack::ScopeStack;

use super::Avm2Graph;
use super::check_enumeration_helpers::set_type_value;

/// Object of a set-type item (Java
/// `SetTypeAVM2Item.getObject` over the five concrete
/// set items).
pub(super) fn set_type_object_full(item: &dyn GraphTargetItem) -> Box<dyn GraphTargetItem> {
    let any = item.as_any();
    if let Some(set_local) = any.downcast_ref::<SetLocalAvm2Item>() {
        set_local.get_object()
    } else if let Some(set_property) = any.downcast_ref::<SetPropertyAvm2Item>() {
        set_property.get_object()
    } else if let Some(set_slot) = any.downcast_ref::<SetSlotAvm2Item>() {
        set_slot.get_object()
    } else if let Some(set_super) = any.downcast_ref::<SetSuperAvm2Item>() {
        set_super.get_object()
    } else if let Some(init_property) = any.downcast_ref::<InitPropertyAvm2Item>() {
        init_property.get_object()
    } else {
        Box::new(crate::graph::model::any_item::AnyItem::new())
    }
}

/// Compound value of a set-type item (Java
/// `SetTypeAVM2Item.getCompoundValue` over the five
/// concrete set items).
fn set_type_compound_value(item: &dyn GraphTargetItem) -> Option<Box<dyn GraphTargetItem>> {
    let any = item.as_any();
    if let Some(set_local) = any.downcast_ref::<SetLocalAvm2Item>() {
        set_local
            .get_compound_value()
            .map(GraphTargetItem::clone_box)
    } else if let Some(set_property) = any.downcast_ref::<SetPropertyAvm2Item>() {
        set_property
            .get_compound_value()
            .map(GraphTargetItem::clone_box)
    } else if let Some(set_slot) = any.downcast_ref::<SetSlotAvm2Item>() {
        set_slot
            .get_compound_value()
            .map(GraphTargetItem::clone_box)
    } else if let Some(set_super) = any.downcast_ref::<SetSuperAvm2Item>() {
        set_super
            .get_compound_value()
            .map(GraphTargetItem::clone_box)
    } else if let Some(init_property) = any.downcast_ref::<InitPropertyAvm2Item>() {
        init_property
            .get_compound_value()
            .map(GraphTargetItem::clone_box)
    } else {
        None
    }
}

impl Avm2Graph {
    /// Java `processOther`: strip trailing continues to
    /// `last_loop_id` from try/catch/finally branches.
    pub(super) fn process_other_impl(
        &self,
        list: &mut [Box<dyn GraphTargetItem>],
        last_loop_id: i64,
    ) {
        let _ = self;
        if list.is_empty() {
            return;
        }
        let mut pos = list.len() - 1;
        if let Some(cont) = list[pos].as_any().downcast_ref::<ContinueItem>() {
            if cont.loop_id != last_loop_id {
                return;
            }
            if list.len() < 2 {
                return;
            }
            pos -= 1;
        }
        let Some(try_item) = list[pos]
            .as_any_mut()
            .downcast_mut::<crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item>(
        ) else {
            return;
        };
        for catch_commands in &mut try_item.catch_commands {
            strip_trailing_continue(catch_commands, last_loop_id);
        }
        if let Some(try_commands) = &mut try_item.try_commands {
            strip_trailing_continue(try_commands, last_loop_id);
        }
        if let Some(finally_commands) = &mut try_item.finally_commands {
            strip_trailing_continue(finally_commands, last_loop_id);
        }
    }

    /// Java `getPrintedChildren`: compound assignments
    /// print object + compound value.
    pub(super) fn get_printed_children_impl(
        &self,
        item: &dyn GraphTargetItem,
    ) -> Option<Vec<Box<dyn GraphTargetItem>>> {
        let _ = self;
        if !crate::flash::abc::avm2::model::set_type_avm2_item::is_set_type_item(item) {
            return None;
        }
        let compound = set_type_compound_value(item)?;
        Some(vec![set_type_object_full(item), compound])
    }

    /// Java `finalProcessAfter`: base pass, then drop
    /// exception-valued set-slot items and unused
    /// exception-valued set-locals.
    pub(super) fn final_process_after_impl(
        &self,
        graph: &mut Graph,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        level: i32,
        local_data: &mut FinalProcessLocalData,
        path: Option<&str>,
    ) {
        graph.base_final_process_after(list, level, local_data, path);
        let mut i = 0;
        while i < list.len() {
            let is_exception_set = {
                let item = list[i].as_ref();
                crate::flash::abc::avm2::model::set_type_avm2_item::is_set_type_item(item)
                    && set_type_value(item).is_some_and(|value| {
                        value
                            .get_through_duplicate()
                            .as_any()
                            .downcast_ref::<ExceptionAvm2Item>()
                            .is_some()
                    })
            };
            if is_exception_set {
                let mut do_remove = false;
                if list[i].as_any().downcast_ref::<SetSlotAvm2Item>().is_some() {
                    do_remove = true;
                }
                if list[i]
                    .as_any()
                    .downcast_ref::<SetLocalAvm2Item>()
                    .is_some()
                {
                    let address = list[i]
                        .base()
                        .src
                        .as_ref()
                        .map_or(0, |src| src.get_address());
                    let set_local_ip = self.code.borrow().adr2pos(address).unwrap_or(-1);
                    // Note: PushScopeIns bypasses usage of the
                    // register for pushscope (Java comment).
                    if local_data.get_register_usage(set_local_ip).is_empty() {
                        do_remove = true;
                    }
                }
                if do_remove {
                    list.remove(i);
                    continue;
                }
            }
            i += 1;
        }
    }

    /// Java `getFinalData`: AVM2 final-process data over
    /// the shared base struct (extension fields; the
    /// register-usage map is cloned from the AVM2 local
    /// data — Java aliases the same map).
    pub(super) fn get_final_data_impl(
        &self,
        local_data: &dyn BaseLocalData,
        loops: Vec<LoopRef>,
    ) -> FinalProcessLocalData {
        let _ = self;
        let mut data = FinalProcessLocalData::new(loops);
        if let Some(a_local_data) = local_data.as_any().downcast_ref::<Avm2LocalData>() {
            data.avm2_local_reg_names
                .clone_from(&a_local_data.local_reg_names);
            data.register_usage
                .clone_from(&a_local_data.set_local_pos_to_get_local_pos.borrow());
            data.avm2_bottom_set_locals
                .clone_from(&a_local_data.bottom_set_locals.borrow());
        }
        data
    }

    /// Java `backupWalkedLocalData`: copies of the
    /// parsed-exception lists (Java returns null when
    /// uninitialized; the port's lists are always
    /// present, so an empty backup restores as a clear,
    /// matching the null case observably).
    pub(super) fn backup_walked_impl(
        &self,
        local_data: &dyn BaseLocalData,
    ) -> Option<Box<dyn Any>> {
        let _ = self;
        let a_local_data = local_data.as_any().downcast_ref::<Avm2LocalData>()?;
        Some(Box::new((
            a_local_data.parsed_exceptions.clone(),
            a_local_data.parsed_exception_ids.clone(),
        )) as Box<dyn Any>)
    }

    /// Java `restoreWalkedLocalData`: restore the
    /// parsed-exception lists in place (Java clears and
    /// re-adds because copies share the lists).
    pub(super) fn restore_walked_impl(
        &self,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        backup: Option<Box<dyn Any>>,
    ) {
        let _ = self;
        let Some(backup) = backup else {
            return;
        };
        let Ok(backup_pair) = backup.downcast::<(Vec<abc::structured::Exception>, Vec<i32>)>()
        else {
            return;
        };
        let mut borrowed = local_data.borrow_mut();
        if let Some(a_local_data) = borrowed.as_any_mut().downcast_mut::<Avm2LocalData>() {
            a_local_data.parsed_exceptions.clear();
            a_local_data.parsed_exceptions.extend(backup_pair.0.clone());
            a_local_data.parsed_exception_ids.clear();
            a_local_data
                .parsed_exception_ids
                .extend(backup_pair.1.clone());
        }
    }

    /// Java `prepareBranchLocalData`: copy the AVM2
    /// local data, then replace the local scope stack
    /// with a fresh stack holding the same items.
    pub(super) fn prepare_branch_impl(
        &self,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
    ) -> Rc<RefCell<dyn BaseLocalData>> {
        let _ = self;
        let borrowed = local_data.borrow();
        let Some(a_local_data) = borrowed.as_any().downcast_ref::<Avm2LocalData>() else {
            return local_data.clone();
        };
        let mut ret = Avm2LocalData::from_other(a_local_data);
        let mut fresh = ScopeStack::allowing_empty();
        for item in ret.local_scope_stack.borrow().items() {
            fresh.push(item.clone_box());
        }
        ret.local_scope_stack = Rc::new(RefCell::new(fresh));
        Rc::new(RefCell::new(ret))
    }
}

/// Removes a trailing continue to `last_loop_id`
/// (Java `processOther` branch cleanup).
fn strip_trailing_continue(list: &mut Vec<Box<dyn GraphTargetItem>>, last_loop_id: i64) {
    if list.is_empty() {
        return;
    }
    let tail = list.len() - 1;
    if let Some(cont) = list[tail].as_any().downcast_ref::<ContinueItem>()
        && cont.loop_id == last_loop_id
    {
        list.remove(tail);
    }
}
