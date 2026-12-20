// SPDX-License-Identifier: LGPL-3.0-or-later
//! Copy constructor split of `AVM2LocalData` (Java
//! `AVM2LocalData(AVM2LocalData)`): shared `Rc`
//! registries alias as in Java; plain collections
//! and base lists clone (documented).

use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::base_local_data::BaseLocalDataBase;

use super::Avm2LocalData;

impl Avm2LocalData {
    /// Constructs from another local data (Java copy
    /// constructor).
    #[must_use]
    pub fn from_other(other: &Avm2LocalData) -> Self {
        Self {
            base: BaseLocalDataBase::share_from(&other.base),
            is_static: other.is_static,
            class_index: other.class_index,
            local_regs: other.local_regs.clone(),
            scope_stack: other.scope_stack.clone(),
            local_scope_stack: other.local_scope_stack.clone(),
            method_body: other.method_body.clone(),
            call_stack: other.call_stack.clone(),
            abc: other.abc.clone(),
            abc_index: other.abc_index.clone(),
            local_reg_names: other.local_reg_names.clone(),
            local_reg_types: other.local_reg_types.clone(),
            fully_qualified_names: other.fully_qualified_names.clone(),
            parsed_exceptions: other.parsed_exceptions.clone(),
            parsed_exception_ids: other.parsed_exception_ids.clone(),
            finally_jumps: other.finally_jumps.clone(),
            finally_jumps_to_finally_index: other.finally_jumps_to_finally_index.clone(),
            finally_index_to_default_graph_part: other.finally_index_to_default_graph_part.clone(),
            ignored_switches: other.ignored_switches.clone(),
            default_parts: other.default_parts.clone(),
            switched_regs: other.switched_regs.clone(),
            push_default_part: other.push_default_part.clone(),
            finally_kinds: other.finally_kinds.clone(),
            finally_throw_parts: other.finally_throw_parts.clone(),
            finally_target_parts: other.finally_target_parts.clone(),
            finally_body_parts: other.finally_body_parts.clone(),
            default_ways: other.default_ways.clone(),
            script_index: other.script_index,
            local_reg_assignment_ips: other.local_reg_assignment_ips.clone(),
            ip: other.ip,
            code: other.code.clone(),
            this_has_default_to_primitive: other.this_has_default_to_primitive,
            set_local_pos_to_get_local_pos: other.set_local_pos_to_get_local_pos.clone(),
            code_stats: other.code_stats.clone(),
            finally_indices_with_double_push: other.finally_indices_with_double_push.clone(),
            in_get_loops: other.in_get_loops,
            seen_methods: other.seen_methods.clone(),
            bottom_set_locals: other.bottom_set_locals.clone(),
            line_start_avm2: other.line_start_avm2.clone(),
        }
    }

    /// Shared-cell constructor used by `AVM2Graph`
    /// branch preparation (Java copy constructor over
    /// the same registries).
    #[must_use]
    pub fn from_other_shared(
        other: &Avm2LocalData,
        local_regs: Rc<
            RefCell<
                crate::graph::fast_hasher::FastHashMap<
                    i32,
                    std::rc::Rc<dyn crate::graph::graph_target_item::GraphTargetItem>,
                >,
            >,
        >,
        code: Option<Rc<RefCell<Avm2Code>>>,
    ) -> Self {
        let mut copied = Self::from_other(other);
        copied.local_regs = local_regs;
        copied.code = code;
        copied
    }
}
