// SPDX-License-Identifier: LGPL-3.0-or-later
//! Branch-command / if-expression / ternar hooks of
//! `AVM2Graph` (layout split of `final_hooks`):
//! `makeAllCommands`, `makeAllBranchCommands`,
//! `getIfExpression`, `handleTernar`.

use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::null_coalesce_avm2_item::NullCoalesceAvm2Item;
use crate::flash::abc::avm2::model::operations::eq_avm2_item::EqAvm2Item;
use crate::flash::abc::avm2::model::operations::neq_avm2_item::NeqAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::translate_stack::TranslateStack;

use super::Avm2Graph;

impl Avm2Graph {
    /// Java `makeAllCommands`: drop anonymous-function
    /// stack items (often obfuscated), then base move.
    pub(super) fn make_all_commands_impl(
        &self,
        graph: &Graph,
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        stack: &mut TranslateStack,
    ) {
        let _ = self;
        strip_new_functions(stack);
        graph.base_make_all_commands(commands, stack);
    }

    /// Java `makeAllBranchCommands`: ternar candidates
    /// keep new-functions via the base move; other
    /// branches use the AVM2 `makeAllCommands` strip.
    pub(super) fn make_all_branch_commands_impl(
        &self,
        graph: &Graph,
        list: &CmdList,
        stack: &mut TranslateStack,
        branches_leave_values: bool,
    ) {
        let _ = self;
        if branches_leave_values {
            graph.make_all_commands_cmd(list, stack);
            return;
        }
        strip_new_functions(stack);
        graph.make_all_commands_cmd(list, stack);
    }

    /// Java `getIfExpression`: pop the result; a
    /// dup-caused marked setlocal is cloned to the
    /// output with its value hidden.
    pub(super) fn get_if_expression_impl(
        &self,
        stack: &mut TranslateStack,
        output: &mut Vec<crate::ir::node::Node>,
    ) -> Option<Box<dyn GraphTargetItem>> {
        let _ = self;
        let result = stack.pop();
        let caused_by_dup = stack
            .get_mark("firstSetLocal")
            .and_then(|mark| mark.as_any().downcast_ref::<SetLocalAvm2Item>())
            .is_some_and(|set_local| set_local.directly_caused_by_dup);
        if caused_by_dup {
            let cloned = stack
                .get_mark("firstSetLocal")
                .map(crate::graph::graph_target_item::GraphTargetItem::clone_box);
            if let Some(set_local) = stack
                .get_mark_mut("firstSetLocal")
                .and_then(|mark| mark.as_any_mut().downcast_mut::<SetLocalAvm2Item>())
            {
                set_local.hide_value = true;
            }
            if let Some(cloned) = cloned {
                output.push(crate::ir::node::Node::from_legacy(cloned));
            }
        }
        result
    }

    /// Java `handleTernar`: eq-null getproperty folds
    /// to a null-conditioned property access; neq-null
    /// folds to null-coalesce. The swf version reads
    /// `self.swf_version` (Java reads it from the
    /// local data built with the same value —
    /// documented equivalent).
    pub(super) fn handle_ternar_impl(&self, ternar: TernarOpItem) -> Box<dyn GraphTargetItem> {
        if self.swf_version < 50 {
            return Box::new(ternar);
        }
        if let Some(eq) = ternar
            .expression
            .as_any()
            .downcast_ref::<EqAvm2Item>()
            .cloned()
        {
            let right_is_null = eq
                .binary_base()
                .right_side
                .as_any()
                .downcast_ref::<NullAvm2Item>()
                .is_some();
            if right_is_null {
                let on_false = ternar.on_false.get_not_coerced();
                if let Some(mut gp) = on_false
                    .as_any()
                    .downcast_ref::<GetPropertyAvm2Item>()
                    .cloned()
                    && gp.object.value_equals(eq.binary_base().left_side.as_ref())
                {
                    gp.null_condition = true;
                    return Box::new(gp);
                }
            }
        }
        if let Some(neq) = ternar
            .expression
            .as_any()
            .downcast_ref::<NeqAvm2Item>()
            .cloned()
        {
            let right_is_null = neq
                .binary_base()
                .right_side
                .as_any()
                .downcast_ref::<NullAvm2Item>()
                .is_some();
            if right_is_null
                && ternar
                    .on_true
                    .value_equals(neq.binary_base().left_side.as_ref())
            {
                return Box::new(NullCoalesceAvm2Item::new_with_src(
                    ternar.base().src.clone(),
                    ternar.base().line_start_item.clone(),
                    ternar.on_true.clone_box(),
                    ternar.on_false.clone_box(),
                ));
            }
        }
        Box::new(ternar)
    }
}

/// Removes anonymous-function items from the stack
/// (Java `makeAllCommands` strip).
fn strip_new_functions(stack: &mut TranslateStack) {
    let mut i = 0;
    while i < stack.items().len() {
        if stack.items()[i]
            .as_any()
            .downcast_ref::<NewFunctionAvm2Item>()
            .is_some()
        {
            stack.items_mut().remove(i);
            continue;
        }
        i += 1;
    }
}
