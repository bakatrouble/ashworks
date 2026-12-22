// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.DeleteActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: name validation uses the
//! documented stand-in; a missing object visits and
//! prints the bare-property branch (Java would NPE in
//! `visit`/`getNeededSources` on a null object).

use std::any::Any;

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
    ActionItem, ActionItemBase, append_no_quotes_tokens, is_valid_name, to_string_no_quotes_text,
};
use super::as2_class_member_scope::As2ClassMemberScope;
use super::direct_value_action_item::DirectValueActionItem;

/// Delete (Java `DeleteActionItem`).
#[derive(Debug)]
pub struct DeleteActionItem {
    action_item: ActionItemBase,
    /// Object operand, when present (Java `object`).
    pub object: Option<crate::graph::item_arena::ItemId>,
    /// Property name item (Java `propertyName`).
    pub property_name: crate::graph::item_arena::ItemId,
    /// Getter-call form (Java `isGetter`).
    pub is_getter: bool,
}

impl DeleteActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            object: self.object.map(|id| arena.copy_subtree(id)),
            property_name: arena.copy_subtree(self.property_name),
            is_getter: self.is_getter,
        }
    }
}

impl DeleteActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            object: self.object,
            property_name: self.property_name,
            is_getter: self.is_getter,
        }
    }
}

impl DeleteActionItem {
    /// Constructs with an object (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        object: crate::graph::item_arena::ItemId,
        property_name: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self::with_optional_object(instruction, line_start_ins, Some(object), property_name)
    }

    /// Constructs with an optional object (Java null
    /// object form).
    #[must_use]
    pub fn with_optional_object(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        object: Option<crate::graph::item_arena::ItemId>,
        property_name: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            object,
            property_name,
            is_getter: false,
        }
    }
}

impl GraphTargetItem for DeleteActionItem {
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
        if let Some(object) = self.object {
            visitor.visit(object);
        }
        visitor.visit(self.property_name);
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
        if let Some(object) = &self.object {
            ret.extend(
                crate::graph::item_arena::with_item(*object, |item| item.get_needed_sources())
                    .unwrap_or_default(),
            );
        }
        ret.extend(
            crate::graph::item_arena::with_item(self.property_name, |item| {
                item.get_needed_sources()
            })
            .unwrap_or_default(),
        );
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        if let Some(object) = &self.object
            && As2ClassMemberScope::can_shorten(*object, self.property_name, local_data)
        {
            let name_toks = append_no_quotes_tokens(
                &**crate::graph::unit_arena::must_rc(self.property_name),
                local_data,
            )
            .render_as2();
            return ItemTokens::literal_as2(&format!("delete {name_toks}"));
        }
        if let Some(object) = &self.object {
            let direct_string = crate::graph::unit_arena::must_rc(self.property_name)
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
                .is_some_and(super::direct_value_action_item::DirectValueActionItem::is_string);
            let tail: String = if direct_string
                && is_valid_name(
                    &to_string_no_quotes_text(
                        &**crate::graph::unit_arena::must_rc(self.property_name),
                        local_data,
                    ),
                    &[],
                ) {
                let name_toks = append_no_quotes_tokens(
                    &**crate::graph::unit_arena::must_rc(self.property_name),
                    local_data,
                )
                .render_as2();
                format!(".{name_toks}")
            } else {
                format!(
                    "[{}]",
                    crate::graph::item_arena::with_item(self.property_name, |item| item
                        .tokens(local_data)
                        .render_as2())
                    .unwrap_or_default()
                )
            };
            return ItemTokens::literal_as2(&format!(
                "delete {}{tail}",
                append_no_quotes_tokens(&**crate::graph::unit_arena::must_rc(*object), local_data,)
                    .render_as2()
            ));
        }
        let inner: String = if is_valid_name(
            &to_string_no_quotes_text(
                &**crate::graph::unit_arena::must_rc(self.property_name),
                local_data,
            ),
            &[],
        ) {
            append_no_quotes_tokens(
                &**crate::graph::unit_arena::must_rc(self.property_name),
                local_data,
            )
            .render_as2()
        } else {
            crate::graph::item_arena::with_item(self.property_name, |item| {
                item.tokens(local_data).render_as2()
            })
            .unwrap_or_default()
        };
        let inner: String = if crate::graph::item_arena::with_item(self.property_name, |item| {
            item.get_precedence()
        })
        .unwrap_or_default()
            > self.get_precedence()
        {
            format!("({inner})")
        } else {
            inner
        };
        ItemTokens::literal_as2(&format!("delete {inner}"))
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
        match other.as_any().downcast_ref::<DeleteActionItem>() {
            Some(other_item) => {
                crate::graph::item_arena::with_item(self.property_name, |item| {
                    item.item_equals(&crate::graph::unit_arena::must_rc(other_item.property_name))
                })
                .unwrap_or_default()
                    && match (&self.object, &other_item.object) {
                        (Some(left), Some(right)) => {
                            crate::graph::item_arena::with_item(*left, |item| {
                                item.item_equals(&crate::graph::unit_arena::must_rc(*right))
                            })
                            .unwrap_or_default()
                        }
                        (None, None) => true,
                        _ => false,
                    }
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<DeleteActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.property_name, other_item.property_name)
                    && match (&self.object, &other_item.object) {
                        (Some(left), Some(right)) => objects_value_equals(*left, *right),
                        (None, None) => true,
                        _ => false,
                    }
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

impl ActionItem for DeleteActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for DeleteActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
