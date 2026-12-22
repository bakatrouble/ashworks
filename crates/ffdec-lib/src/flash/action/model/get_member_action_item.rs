// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.GetMemberActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: highlight/wrap hooks on the
//! writer are dropped (no plain-core equivalents);
//! identifier printing/validation use the documented
//! stand-ins in `action_item`.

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
    ActionItem, ActionItemBase, is_valid_name, print_identifier, strip_quotes_tokens,
};
use super::as2_class_member_scope::As2ClassMemberScope;
use super::direct_value_action_item::DirectValueActionItem;

/// Get member (Java `GetMemberActionItem`).
#[derive(Debug)]
pub struct GetMemberActionItem {
    action_item: ActionItemBase,
    /// Object expression (Java `object`).
    pub object: crate::graph::item_arena::ItemId,
    /// Member name item (Java `memberName`).
    pub member_name: crate::graph::item_arena::ItemId,
    /// Print the raw (obfuscated) member name (Java
    /// `printObfuscatedMemberName`).
    pub print_obfuscated_member_name: bool,
    /// Getter-call form (`__get__` in `toSource`) (Java
    /// `isGetter`).
    pub is_getter: bool,
}

impl GetMemberActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            object: arena.copy_subtree(self.object),
            member_name: arena.copy_subtree(self.member_name),
            print_obfuscated_member_name: self.print_obfuscated_member_name,
            is_getter: self.is_getter,
        }
    }
}

impl GetMemberActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            object: self.object,
            member_name: self.member_name,
            print_obfuscated_member_name: self.print_obfuscated_member_name,
            is_getter: self.is_getter,
        }
    }
}

impl GetMemberActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        object: crate::graph::item_arena::ItemId,
        member_name: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            object,
            member_name,
            print_obfuscated_member_name: false,
            is_getter: false,
        }
    }
}

impl GraphTargetItem for GetMemberActionItem {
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
        visitor.visit(self.object);
        visitor.visit(self.member_name);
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
            crate::graph::item_arena::with_item(self.object, |item| item.get_needed_sources())
                .unwrap_or_default(),
        );
        ret.extend(
            crate::graph::item_arena::with_item(self.member_name, |item| item.get_needed_sources())
                .unwrap_or_default(),
        );
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        if As2ClassMemberScope::can_shorten(self.object, self.member_name, local_data) {
            let name_toks = strip_quotes_tokens(
                &**crate::graph::unit_arena::must_rc(self.member_name),
                local_data,
            )
            .render_as2();
            return ItemTokens::literal_as2(&(name_toks));
        }
        let object_toks = crate::graph::item_arena::with_item(self.object, |item| {
            item.tokens(local_data).render_as2()
        })
        .unwrap_or_default();
        let member_rc = crate::graph::unit_arena::must_rc(self.member_name);
        let direct = member_rc.as_any().downcast_ref::<DirectValueActionItem>();
        if direct.is_some() && self.print_obfuscated_member_name {
            let inner = strip_quotes_tokens(
                &**crate::graph::unit_arena::must_rc(self.member_name),
                local_data,
            )
            .render_as2();
            return ItemTokens::literal_as2(&format!("{object_toks}.{}", print_identifier(&inner)));
        }
        let bracket = match direct {
            None => true,
            Some(item) => {
                !item.is_string()
                    || (!self.print_obfuscated_member_name
                        && !is_valid_name(&item.to_string_no_quotes(local_data), &[]))
            }
        };
        if bracket {
            let name_toks = crate::graph::item_arena::with_item(self.member_name, |item| {
                item.tokens(local_data).render_as2()
            })
            .unwrap_or_default();
            return ItemTokens::literal_as2(&format!("{object_toks}[{name_toks}]"));
        }
        ItemTokens::literal_as2(&format!(
            "{object_toks}.{}",
            strip_quotes_tokens(
                &**crate::graph::unit_arena::must_rc(self.member_name),
                local_data
            )
            .render_as2()
        ))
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
        match other.as_any().downcast_ref::<GetMemberActionItem>() {
            Some(other_item) => {
                crate::graph::item_arena::with_item(self.object, |item| {
                    item.item_equals(&crate::graph::unit_arena::must_rc(other_item.object))
                })
                .unwrap_or_default()
                    && crate::graph::item_arena::with_item(self.member_name, |item| {
                        item.item_equals(&crate::graph::unit_arena::must_rc(other_item.member_name))
                    })
                    .unwrap_or_default()
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<GetMemberActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.object, other_item.object)
                    && objects_value_equals(self.member_name, other_item.member_name)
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

impl ActionItem for GetMemberActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for GetMemberActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
