// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.CallMethodActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110); name validation uses the documented
//! stand-in; Java `value instanceof Long` maps to
//! `PushValue::Int`.

use std::any::Any;

use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{
    ActionItem, ActionItemBase, append_nl_tokens, append_no_quotes_tokens, is_valid_name,
    items_list_equals, items_list_value_equals, to_string_no_quotes_text,
};
use super::as2_class_member_scope::As2ClassMemberScope;
use super::direct_value_action_item::DirectValueActionItem;

/// Call method (Java `CallMethodActionItem`).
#[derive(Debug)]
pub struct CallMethodActionItem {
    action_item: ActionItemBase,
    /// Method name item (Java `methodName`).
    pub method_name: crate::graph::item_arena::ItemId,
    /// Script object item (Java `scriptObject`).
    pub script_object: crate::graph::item_arena::ItemId,
    /// Arguments (Java `arguments`).
    pub arguments: Vec<crate::graph::item_arena::ItemId>,
    /// Getter-call form (Java `isGetter`).
    pub is_getter: bool,
}

impl CallMethodActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            method_name: arena.copy_subtree(self.method_name),
            script_object: arena.copy_subtree(self.script_object),
            arguments: self
                .arguments
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            is_getter: self.is_getter,
        }
    }
}

impl CallMethodActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            method_name: self.method_name,
            script_object: self.script_object,
            arguments: self.arguments.clone(),
            is_getter: self.is_getter,
        }
    }
}

impl CallMethodActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        script_object: crate::graph::item_arena::ItemId,
        method_name: crate::graph::item_arena::ItemId,
        arguments: Vec<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            method_name,
            script_object,
            arguments,
            is_getter: false,
        }
    }
}

impl GraphTargetItem for CallMethodActionItem {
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
        visitor.visit(self.script_object);
        visitor.visit(self.method_name);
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
            crate::graph::item_arena::with_item(self.method_name, |item| item.get_needed_sources())
                .unwrap_or_default(),
        );
        ret.extend(
            crate::graph::item_arena::with_item(self.script_object, |item| {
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
        let head: String = if let Some(direct) = crate::graph::unit_arena::must_rc(self.method_name)
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
        {
            let blank_method = matches!(direct.value, PushValue::Undefined)
                || matches!(&direct.value, PushValue::Str(text) if text.is_empty());
            if blank_method {
                crate::graph::item_arena::with_item(self.script_object, |item| {
                    item.tokens(local_data).render_as2()
                })
                .unwrap_or_default()
            } else if As2ClassMemberScope::can_shorten(
                self.script_object,
                self.method_name,
                local_data,
            ) {
                append_no_quotes_tokens(
                    &**crate::graph::unit_arena::must_rc(self.method_name),
                    local_data,
                )
                .render_as2()
            } else {
                let long_object = crate::graph::unit_arena::must_rc(self.script_object)
                    .as_any()
                    .downcast_ref::<DirectValueActionItem>()
                    .is_some_and(|item| matches!(item.value, PushValue::Int(_)));
                let object_toks = crate::graph::item_arena::with_item(self.script_object, |item| {
                    item.tokens(local_data).render_as2()
                })
                .unwrap_or_default();
                let object_toks: String =
                    if crate::graph::item_arena::with_item(self.script_object, |item| {
                        item.get_precedence()
                    })
                    .unwrap_or_default()
                        > self.get_precedence()
                        || long_object
                    {
                        format!("({object_toks})")
                    } else {
                        object_toks
                    };
                let register_method = matches!(direct.value, PushValue::Register(_));
                let member_toks: String = if !register_method
                    && is_valid_name(
                        &to_string_no_quotes_text(
                            &**crate::graph::unit_arena::must_rc(self.method_name),
                            local_data,
                        ),
                        &[],
                    ) {
                    let name_toks = append_no_quotes_tokens(
                        &**crate::graph::unit_arena::must_rc(self.method_name),
                        local_data,
                    )
                    .render_as2();
                    format!(".{name_toks}")
                } else {
                    let name_toks = crate::graph::item_arena::with_item(self.method_name, |item| {
                        item.tokens(local_data).render_as2()
                    })
                    .unwrap_or_default();
                    format!("[{name_toks}]")
                };
                format!("{object_toks}{member_toks}")
            }
        } else {
            let object_toks = crate::graph::item_arena::with_item(self.script_object, |item| {
                item.tokens(local_data).render_as2()
            })
            .unwrap_or_default();
            let object_toks: String =
                if crate::graph::item_arena::with_item(self.script_object, |item| {
                    item.get_precedence()
                })
                .unwrap_or_default()
                    > self.get_precedence()
                {
                    format!("({object_toks})")
                } else {
                    object_toks
                };
            let name_toks = crate::graph::item_arena::with_item(self.method_name, |item| {
                item.tokens_try_with(local_data, "", false).render_as2()
            })
            .unwrap_or_default();
            format!("{object_toks}[{name_toks}]")
        };
        let args_toks: Vec<String> = self
            .arguments
            .iter()
            .map(|arg| {
                append_nl_tokens(&**crate::graph::unit_arena::must_rc(*arg), local_data)
                    .render_as2()
            })
            .collect();
        ItemTokens::literal_as2(&format!("{head}({})", args_toks.join(",")))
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
        match other.as_any().downcast_ref::<CallMethodActionItem>() {
            Some(other_item) => {
                crate::graph::item_arena::with_item(self.method_name, |item| {
                    item.item_equals(&crate::graph::unit_arena::must_rc(other_item.method_name))
                })
                .unwrap_or_default()
                    && crate::graph::item_arena::with_item(self.script_object, |item| {
                        item.item_equals(&crate::graph::unit_arena::must_rc(
                            other_item.script_object,
                        ))
                    })
                    .unwrap_or_default()
                    && items_list_equals(&self.arguments, &other_item.arguments)
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<CallMethodActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.method_name, other_item.method_name)
                    && objects_value_equals(self.script_object, other_item.script_object)
                    && items_list_value_equals(&self.arguments, &other_item.arguments)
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

impl ActionItem for CallMethodActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for CallMethodActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
