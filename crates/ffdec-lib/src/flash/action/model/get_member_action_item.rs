// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.GetMemberActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: highlight/wrap hooks on the
//! writer are dropped (no plain-core equivalents);
//! identifier printing/validation use the documented
//! stand-ins in `action_item`.

use ash_ast::as2::ast::{Expr as As2Expr, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{PRECEDENCE_PRIMARY, TargetBase, objects_value_equals};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_enum::GraphItem;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::token_render::as2_option_expr;
use crate::graph::type_item::TypeItem;

use super::action_item::{
    ActionItem, ActionItemBase, is_valid_name, print_identifier, strip_quotes_tokens,
};
use super::as2_class_member_scope::As2ClassMemberScope;
use super::direct_value_action_item::DirectValueActionItem;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// Get member (Java `GetMemberActionItem`).
#[derive(Debug)]
pub struct GetMemberActionItem {
    action_item: ActionItemBase,
    /// Object expression (Java `object`).
    pub object: ItemId,
    /// Member name item (Java `memberName`).
    pub member_name: ItemId,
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
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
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
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        object: ItemId,
        member_name: ItemId,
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

impl GetMemberActionItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.object);
        visitor.visit(self.member_name);
    }

    pub(crate) fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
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
        ret.extend(with_item(self.object, GraphItem::get_needed_sources).unwrap_or_default());
        ret.extend(with_item(self.member_name, GraphItem::get_needed_sources).unwrap_or_default());
        ret
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        if As2ClassMemberScope::can_shorten(self.object, self.member_name, shared, state) {
            return strip_quotes_tokens(&must_rc(self.member_name), shared, state);
        }
        let object_expr =
            as2_option_expr(with_item(self.object, |item| item.tokens(shared, state)));
        let member_rc = must_rc(self.member_name);
        let direct = member_rc.as_item::<DirectValueActionItem>();
        let field_expr = if direct.is_some() && self.print_obfuscated_member_name {
            let inner = strip_quotes_tokens(&must_rc(self.member_name), shared, state).render_as2();
            As2Expr::string(print_identifier(&inner))
        } else {
            let bracket = match direct {
                None => true,
                Some(item) => {
                    !item.is_string()
                        || (!self.print_obfuscated_member_name
                            && !is_valid_name(&item.to_string_no_quotes(shared, state), &[]))
                }
            };
            if bracket {
                as2_option_expr(with_item(self.member_name, |item| {
                    item.tokens(shared, state)
                }))
            } else {
                let name_text =
                    strip_quotes_tokens(&must_rc(self.member_name), shared, state).render_as2();
                As2Expr::string(name_text)
            }
        };
        ItemTokens::as2_expr(As2Spanned::new(
            As2Span::default(),
            As2ExprKind::Field(Box::new(object_expr), Box::new(field_expr)),
        ))
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        match other.as_item::<GetMemberActionItem>() {
            Some(other_item) => {
                with_item(self.object, |item| {
                    item.item_equals(&must_rc(other_item.object))
                })
                .unwrap_or_default()
                    && with_item(self.member_name, |item| {
                        item.item_equals(&must_rc(other_item.member_name))
                    })
                    .unwrap_or_default()
            }
            None => false,
        }
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        match other.as_item::<GetMemberActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.object, other_item.object)
                    && objects_value_equals(self.member_name, other_item.member_name)
            }
            None => false,
        }
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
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
