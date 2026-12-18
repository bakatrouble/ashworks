// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2Code.toGraphTargetItems` (graph
//! translation entry plus trait-initializer
//! promotion). Script/class tail and declarations
//! live in `to_graph_items_script`; slot collection
//! helpers in `to_graph_items_helpers`. Multiname
//! equality ports as pool-index equality
//! (documented proxy, cf. helpers module doc).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use abc::structured::{Abc, MethodBody, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::graph::avm2_graph::translate_via_graph;
use crate::flash::abc::avm2::instructions::ins_behavior::multiname_to_type::multiname_to_type;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::helpers::graph_text_writer::{
    TRAIT_INSTANCE_INITIALIZER, TRAIT_SCRIPT_INITIALIZER,
};
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::scope_stack::ScopeStack;

use super::Avm2Code;
use super::inject_declarations::move_super_out_of_early_return;
use super::to_graph_items_declarations::inject_to_graph_declarations;
use super::to_graph_items_promote::promote_trait_initializers;
use super::to_graph_items_script::finish_trait_list;

impl Avm2Code {
    /// Java `toGraphTargetItems`.
    #[allow(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        clippy::implicit_hasher,
        clippy::needless_pass_by_value,
        reason = "Java signature arity (21 params) forwarded to translateViaGraph (owned sets like Java); promotion loop mirrors the Java indexed loop"
    )]
    pub fn to_graph_target_items(
        &mut self,
        used_deobfuscations: HashSet<String>,
        swf_version: i32,
        call_stack: Vec<Rc<MethodBody>>,
        abc_index: Option<Rc<dyn std::any::Any>>,
        this_has_default_to_primitive: bool,
        convert_data: &mut ConvertData,
        path: &str,
        method_index: i32,
        is_static: bool,
        script_index: i32,
        class_index: i32,
        abc: Rc<Abc>,
        body: Option<Rc<MethodBody>>,
        local_reg_names: HashMap<i32, String>,
        scope_stack: Rc<RefCell<ScopeStack>>,
        initializer_type: i32,
        fully_qualified_names: Vec<DottedChain>,
        init_traits: Option<Vec<Trait>>,
        static_operation: i32,
        local_reg_assignment_ips: Rc<RefCell<crate::graph::fast_hasher::FastHashMap<i32, i32>>>,
        init_trait_classes: Vec<i32>,
    ) -> Vec<Box<dyn GraphTargetItem>> {
        self.init_to_source();
        let constants = Avm2ConstantPool::new(abc.clone());
        let reg_count = self.get_register_count();
        let mut local_regs: crate::graph::fast_hasher::FastHashMap<i32, Box<dyn GraphTargetItem>> =
            crate::graph::fast_hasher::fast_hash_map();
        // Upstream bug preserved in effect: the Java loop
        // always puts key 0 (`localRegs.put(0, ...)` in the
        // loop), so the final map holds one fresh undefined
        // item at key 0 whenever reg_count > 0. Collapsing
        // the loop to a single insert yields the identical
        // map; the literal loop hangs on garbage bodies
        // whose setlocal operands make reg_count enormous
        // (FLEX-243 corpus bodies).
        if reg_count > 0 {
            local_regs.insert(0, Box::new(UndefinedAvm2Item::new(None, None)));
        }
        let mut local_reg_types: crate::graph::fast_hasher::FastHashMap<
            i32,
            Box<dyn GraphTargetItem>,
        > = crate::graph::fast_hasher::fast_hash_map();
        if let Some(method) = abc
            .methods
            .get(usize::try_from(method_index).unwrap_or(usize::MAX))
        {
            for (i, param_type) in method.params.iter().enumerate() {
                if let Some(type_item) = multiname_to_type(
                    &constants,
                    &used_deobfuscations,
                    i32::try_from(*param_type).unwrap_or(0),
                ) {
                    local_reg_types.insert(i32::try_from(i).unwrap_or(0) + 1, type_item);
                }
            }
        }
        let code_cell = Rc::new(RefCell::new(self.clone()));
        // Java passes the same localRegs/localRegTypes
        // maps to both attempts; share the cells here.
        let local_regs_cell = Rc::new(RefCell::new(local_regs));
        let local_reg_types_cell = Rc::new(RefCell::new(local_reg_types));
        let translate = |second_pass| {
            translate_via_graph(
                used_deobfuscations.clone(),
                swf_version,
                second_pass,
                call_stack.clone(),
                abc_index.clone(),
                path,
                code_cell.clone(),
                abc.clone(),
                body.clone(),
                is_static,
                script_index,
                class_index,
                local_regs_cell.clone(),
                scope_stack.clone(),
                local_reg_names.clone(),
                local_reg_types_cell.clone(),
                fully_qualified_names.clone(),
                static_operation,
                local_reg_assignment_ips.clone(),
                this_has_default_to_primitive,
            )
        };
        let mut list = match translate(None) {
            Ok(items) => items,
            Err(second_pass) => translate(Some(second_pass.get_data().clone())).unwrap_or_default(),
        };

        let mut script_local_initializers: HashSet<usize> = HashSet::new();
        if let Some(init_traits_vec) = &init_traits {
            promote_trait_initializers(
                &mut list,
                &constants,
                &used_deobfuscations,
                initializer_type,
                method_index,
                is_static,
                class_index,
                &abc,
                body.as_deref(),
                &fully_qualified_names,
                init_traits_vec,
                &init_trait_classes,
                convert_data,
                &mut script_local_initializers,
            );
        }

        // Trailing trims (Java lines 2973-2999).
        let mut last_pos = list.len().saturating_sub(1);
        if list
            .get(last_pos)
            .is_some_and(|item| item.as_any().downcast_ref::<ScriptEndItem>().is_some())
        {
            last_pos = last_pos.saturating_sub(1);
        }
        if list
            .get(last_pos)
            .is_some_and(|item| {
                item.as_any()
                    .downcast_ref::<crate::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item>()
                    .is_some()
            })
        {
            list.remove(last_pos);
        }
        if initializer_type == TRAIT_INSTANCE_INITIALIZER {
            move_super_out_of_early_return(&mut list);
        }
        if initializer_type == TRAIT_SCRIPT_INITIALIZER
            && let Some(rv) = list
                .get(last_pos)
                .and_then(|item| item.as_any().downcast_ref::<crate::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item>())
                .cloned()
        {
            let value = rv.get_value().map(crate::graph::graph_target_item::GraphTargetItem::clone_box);
            match value {
                Some(value)
                    if value
                        .as_any()
                        .downcast_ref::<LocalRegAvm2Item>()
                        .is_none() =>
                {
                    list[last_pos] = value;
                }
                _ => {
                    list.remove(last_pos);
                }
            }
        }

        list = finish_trait_list(
            list,
            initializer_type,
            is_static,
            script_index,
            class_index,
            method_index,
            &abc,
            convert_data,
            init_traits.as_deref(),
            &script_local_initializers,
        );
        if list.is_empty()
            && (initializer_type
                == crate::flash::helpers::graph_text_writer::TRAIT_CLASS_INITIALIZER
                || initializer_type == TRAIT_SCRIPT_INITIALIZER)
        {
            return list;
        }

        if let Some(body_ref) = &body {
            inject_to_graph_declarations(
                &mut list,
                &abc,
                body_ref,
                &used_deobfuscations,
                &local_reg_names,
                reg_count,
            );
        }
        let _ = constants;
        list
    }
}
