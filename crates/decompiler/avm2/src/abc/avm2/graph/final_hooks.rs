// SPDX-License-Identifier: LGPL-3.0-or-later
//! Small final-process hooks of `AVM2Graph`
//! (`processOther`, `finalProcessAfter`,
//! `getFinalData`,
//! `backupWalkedLocalData`/`restoreWalkedLocalData`,
//! `prepareBranchLocalData`). The `finalProcess`
//! body lives in `final_process` submodules.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use crate::abc::avm2_local_data::Avm2LocalData;
use ffdec_graph::base_local_data::BaseLocalData;
use ffdec_graph::final_process_local_data::FinalProcessLocalData;
use ffdec_graph::loop_::LoopRef;
use ffdec_graph::scope_stack::ScopeStack;

use super::Avm2Graph;

impl Avm2Graph {
    /// Java `processOther`: strip trailing continues to
    /// `last_loop_id` from try/catch/finally branches.
    pub(super) fn process_other_avm2(&self, list: &mut [ffdec_graph::ir::Stmt], last_loop_id: i64) {
        let _ = self;
        if list.is_empty() {
            return;
        }
        let mut pos = list.len() - 1;
        if let ffdec_graph::ir::Stmt::Continue { loop_id, .. } = &list[pos] {
            if *loop_id != last_loop_id {
                return;
            }
            if list.len() < 2 {
                return;
            }
            pos -= 1;
        }
        let ffdec_graph::ir::Stmt::Try {
            body,
            catches,
            finally,
        } = &mut list[pos]
        else {
            return;
        };
        for catch in catches.iter_mut() {
            strip_trailing_continue(&mut catch.body, last_loop_id);
        }
        strip_trailing_continue(body, last_loop_id);
        if let Some(finally_commands) = finally {
            strip_trailing_continue(finally_commands, last_loop_id);
        }
    }

    /// Java `getFinalData`: AVM2 final-process data over
    /// the shared base struct (extension fields; the
    /// register-usage map is cloned from the AVM2 local
    /// data — Java aliases the same map).
    pub(super) fn get_final_data_avm2(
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
    pub(super) fn backup_walked_avm2(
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
    pub(super) fn restore_walked_avm2(
        &self,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        backup: Option<Box<dyn Any>>,
    ) {
        let _ = self;
        let Some(backup) = backup else {
            return;
        };
        let Ok(backup_pair) =
            backup.downcast::<(Vec<ash_abc_core::structured::Exception>, Vec<i32>)>()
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
    pub(super) fn prepare_branch_avm2(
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
        for item in ret.local_scope_stack.borrow().items_ids() {
            fresh.push(item);
        }
        ret.local_scope_stack = Rc::new(RefCell::new(fresh));
        Rc::new(RefCell::new(ret))
    }
}

/// Removes a trailing continue to `last_loop_id`
/// (Java `processOther` branch cleanup).
fn strip_trailing_continue(list: &mut Vec<ffdec_graph::ir::Stmt>, last_loop_id: i64) {
    if list.is_empty() {
        return;
    }
    let tail = list.len() - 1;
    if matches!(&list[tail], ffdec_graph::ir::Stmt::Continue { loop_id, .. } if *loop_id == last_loop_id)
    {
        list.remove(tail);
    }
}
