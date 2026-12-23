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
use ash_ast::as2::ast::{Expr as As2Expr, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{
    ActionItem, ActionItemBase, append_no_quotes_tokens, is_valid_name, to_string_no_quotes,
};
use super::as2_class_member_scope::As2ClassMemberScope;
use super::direct_value_action_item::DirectValueActionItem;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// Delete (Java `DeleteActionItem`).
#[derive(Debug)]
pub struct DeleteActionItem {
    action_item: ActionItemBase,
    /// Object operand, when present (Java `object`).
    pub object: Option<ItemId>,
    /// Property name item (Java `propertyName`).
    pub property_name: ItemId,
    /// Getter-call form (Java `isGetter`).
    pub is_getter: bool,
}

impl DeleteActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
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
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        object: ItemId,
        property_name: ItemId,
    ) -> Self {
        Self::with_optional_object(instruction, line_start_ins, Some(object), property_name)
    }

    /// Constructs with an optional object (Java null
    /// object form).
    #[must_use]
    pub fn with_optional_object(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        object: Option<ItemId>,
        property_name: ItemId,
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

    fn get_through_not_compilable<'a>(&self, self_id: ItemId) -> Option<ItemId> {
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
            ret.extend(with_item(*object, |item| item.get_needed_sources()).unwrap_or_default());
        }
        ret.extend(
            with_item(self.property_name, |item| item.get_needed_sources()).unwrap_or_default(),
        );
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let delete_expr = |inner: As2Expr| {
            ItemTokens::as2_expr(As2Spanned::new(
                As2Span::default(),
                As2ExprKind::Delete(Box::new(inner)),
            ))
        };
        if let Some(object) = &self.object
            && As2ClassMemberScope::can_shorten(*object, self.property_name, local_data)
        {
            let name =
                append_no_quotes_tokens(&**must_rc(self.property_name), local_data).expr_as2();
            return delete_expr(name);
        }
        if let Some(object) = &self.object {
            let direct_string = must_rc(self.property_name)
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
                .is_some_and(DirectValueActionItem::is_string);
            let object = append_no_quotes_tokens(&**must_rc(*object), local_data).expr_as2();
            let name = if direct_string
                && is_valid_name(
                    &to_string_no_quotes(&**must_rc(self.property_name), local_data),
                    &[],
                ) {
                As2Expr::string(
                    append_no_quotes_tokens(&**must_rc(self.property_name), local_data)
                        .render_as2(),
                )
            } else {
                with_item(self.property_name, |item| item.tokens(local_data)).map_or_else(
                    || As2Spanned::new(As2Span::default(), As2ExprKind::Placeholder(String::new())),
                    ItemTokens::expr_as2,
                )
            };
            return delete_expr(As2Spanned::new(
                As2Span::default(),
                As2ExprKind::Field(Box::new(object), Box::new(name)),
            ));
        }
        let inner: As2Expr = if is_valid_name(
            &to_string_no_quotes(&**must_rc(self.property_name), local_data),
            &[],
        ) {
            append_no_quotes_tokens(&**must_rc(self.property_name), local_data).expr_as2()
        } else {
            with_item(self.property_name, |item| item.tokens(local_data)).map_or_else(
                || As2Spanned::new(As2Span::default(), As2ExprKind::Placeholder(String::new())),
                ItemTokens::expr_as2,
            )
        };
        let inner = if with_item(self.property_name, |item| item.get_precedence())
            .unwrap_or_default()
            > self.get_precedence()
        {
            As2Spanned::new(
                As2Span::default(),
                As2ExprKind::Parenthesis(Box::new(inner)),
            )
        } else {
            inner
        };
        delete_expr(inner)
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        match other.as_any().downcast_ref::<DeleteActionItem>() {
            Some(other_item) => {
                with_item(self.property_name, |item| {
                    item.item_equals(&must_rc(other_item.property_name))
                })
                .unwrap_or_default()
                    && match (&self.object, &other_item.object) {
                        (Some(left), Some(right)) => {
                            with_item(*left, |item| item.item_equals(&must_rc(*right)))
                                .unwrap_or_default()
                        }
                        (None, None) => true,
                        _ => false,
                    }
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &ItemRc) -> bool {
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

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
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
