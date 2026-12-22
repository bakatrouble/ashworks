// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.CallFunctionActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: highlight data dropped;
//! `spaceBeforeCallParenthesis` landed (6e-110); name validation uses the
//! documented `is_valid_name` stand-in.

use std::any::Any;

use crate::flash::EcmaValue;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{
    ActionItem, ActionItemBase, append_nl_tokens, append_no_quotes_tokens, is_valid_name,
    items_list_equals, items_list_value_equals, to_string_no_quotes_text,
};
use super::direct_value_action_item::DirectValueActionItem;

/// Call function (Java `CallFunctionActionItem`).
#[derive(Debug)]
pub struct CallFunctionActionItem {
    action_item: ActionItemBase,
    /// Function name item (Java `functionName`).
    pub function_name: crate::graph::item_arena::ItemId,
    /// Arguments (Java `arguments`).
    pub arguments: Vec<crate::graph::item_arena::ItemId>,
    /// Resolved function item (Java
    /// `calculatedFunction`).
    pub calculated_function: Option<crate::graph::item_arena::ItemId>,
}

impl CallFunctionActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            function_name: arena.copy_subtree(self.function_name),
            arguments: self
                .arguments
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            calculated_function: self.calculated_function.map(|id| arena.copy_subtree(id)),
        }
    }
}

impl CallFunctionActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            function_name: self.function_name,
            arguments: self.arguments.clone(),
            calculated_function: self.calculated_function,
        }
    }
}

impl CallFunctionActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        function_name: crate::graph::item_arena::ItemId,
        arguments: Vec<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            function_name,
            arguments,
            calculated_function: None,
        }
    }
}

impl GraphTargetItem for CallFunctionActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit_all(&self.arguments);
        visitor.visit(self.function_name);
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret: Vec<GraphSourceItemPos> = Vec::new();
        if let Some(src) = &self.base().src {
            ret.push(GraphSourceItemPos::new(*src, self.get_pos()));
        }
        ret.extend(
            self.base()
                .more_src
                .iter()
                .map(|pos| GraphSourceItemPos::new(pos.item, pos.pos)),
        );
        ret.extend(
            crate::graph::item_arena::with_item(self.function_name, |item| {
                item.get_needed_sources()
            })
            .unwrap_or_default(),
        );
        for arg in &self.arguments {
            ret.extend(
                crate::graph::item_arena::with_item(*arg, |item| item.get_needed_sources())
                    .unwrap_or_default(),
            );
        }
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let callee: String = if crate::graph::unit_arena::must_rc(self.function_name)
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .is_some()
        {
            if is_valid_name(
                &to_string_no_quotes_text(
                    &**crate::graph::unit_arena::must_rc(self.function_name),
                    local_data,
                ),
                &[],
            ) {
                append_no_quotes_tokens(
                    &**crate::graph::unit_arena::must_rc(self.function_name),
                    local_data,
                )
                .render_as2()
            } else {
                crate::graph::item_arena::with_item(self.function_name, |item| {
                    item.tokens(local_data).render_as2()
                })
                .unwrap_or_default()
            }
        } else {
            let name_toks = crate::graph::item_arena::with_item(self.function_name, |item| {
                item.tokens_try_with(local_data, "", false).render_as2()
            })
            .unwrap_or_default();
            if crate::graph::item_arena::with_item(self.function_name, |item| item.get_precedence())
                .unwrap_or_default()
                > self.get_precedence()
            {
                format!("({name_toks})")
            } else {
                name_toks
            }
        };
        let args_toks: Vec<String> = self
            .arguments
            .iter()
            .map(|arg| {
                append_nl_tokens(&**crate::graph::unit_arena::must_rc(*arg), local_data)
                    .render_as2()
            })
            .collect();
        ItemTokens::literal_as2(&format!("{callee}({})", args_toks.join(",")))
    }

    fn is_compile_time(&self) -> bool {
        // Java: the resolved function's compile-time
        // status (dependency-cycle guard dropped; port
        // box trees cannot cycle).
        self.calculated_function.is_some_and(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |item| item.is_compile_time())
                .unwrap_or(false)
        })
    }

    fn get_result(&self) -> Option<EcmaValue> {
        self.calculated_function.and_then(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |item| item.get_result())
                .unwrap_or_default()
        })
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<CallFunctionActionItem>() {
            Some(other_item) => {
                crate::graph::item_arena::with_item(self.function_name, |item| {
                    item.item_equals(&crate::graph::unit_arena::must_rc(other_item.function_name))
                })
                .unwrap_or_default()
                    && items_list_equals(&self.arguments, &other_item.arguments)
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<CallFunctionActionItem>() {
            Some(other_item) => {
                crate::graph::graph_target_item::objects_value_equals(
                    self.function_name,
                    other_item.function_name,
                ) && items_list_value_equals(&self.arguments, &other_item.arguments)
            }
            None => false,
        }
    }

    fn arena_deep_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl ActionItem for CallFunctionActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for CallFunctionActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
