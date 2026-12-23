// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.GetVariableActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: highlight data dropped;
//! identifier printing/validation use the documented
//! stand-ins in `action_item`.
//!
//! Aliasing: Java `setComputedValue` assigns
//! the reference (`GetVariableActionItem.java:152-161`)
//! and the shallow `Object.clone()`
//! (`GraphTargetItem.java:1115-1117`) shares it, so the
//! port holds `computed_value` in an `Rc` and clones it
//! in O(1). The setter still replaces the whole field
//! (recomputing the cached compile-time/result flags from
//! the new value, as Java does); no consumer mutates
//! through the shared value — readers use the cached
//! flags or `computed_value()` read-only.

use std::any::Any;

use ash_ast::as2::ast::{Expr as As2Expr, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::flash::EcmaValue;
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
use super::direct_value_action_item::DirectValueActionItem;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// Get variable (Java `GetVariableActionItem`).
const COMPUTED_COMPILE_TIME_FLAG: u8 = 1;
const COMPUTED_VARIABLE_COMPUTED_FLAG: u8 = 1 << 1;
const IS_SIMPLE_FLAG: u8 = 1 << 2;

#[derive(Debug)]
pub struct GetVariableActionItem {
    action_item: ActionItemBase,
    /// Variable name item (Java `name`).
    pub name: ItemId,
    /// Print the raw (obfuscated) name form (Java
    /// `printObfuscatedName`).
    pub print_obfuscated_name: bool,
    computed_value: Option<ItemId>,
    computed_result: Option<EcmaValue>,
    /// Flag bits: computed-compile-time /
    /// computed-variable-computed / simple (see the
    /// `*_FLAG` consts above).
    flags: u8,
}

impl GetVariableActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            name: arena.copy_subtree(self.name),
            print_obfuscated_name: self.print_obfuscated_name,
            computed_value: self.computed_value.map(|id| arena.copy_subtree(id)),
            computed_result: self.computed_result.clone(),
            flags: self.flags,
        }
    }
}

impl GetVariableActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            name: self.name,
            print_obfuscated_name: self.print_obfuscated_name,
            computed_value: self.computed_value,
            computed_result: self.computed_result.clone(),
            flags: self.flags,
        }
    }
}

impl GetVariableActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        name: ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            name,
            print_obfuscated_name: false,
            computed_value: None,
            computed_result: None,
            flags: 0,
        }
    }

    /// Sets the computed value cache (Java
    /// `setComputedValue`).
    pub fn set_computed_value(&mut self, computed_value: Option<ItemId>) {
        self.set_computed_compiletime(false);
        self.computed_result = None;
        self.set_computed_variable_computed(false);
        if let Some(value) = &computed_value {
            self.set_computed_compiletime(
                with_item(*value, |item| item.is_compile_time()).unwrap_or_default(),
            );
            if self.computed_compiletime() {
                self.computed_result =
                    with_item(*value, |item| item.get_result()).unwrap_or_default();
            }
            self.set_computed_variable_computed(
                with_item(*value, |item| item.is_variable_computed()).unwrap_or_default(),
            );
        }
        self.computed_value = computed_value;
    }

    fn set_computed_compiletime(&mut self, on: bool) {
        if on {
            self.flags |= COMPUTED_COMPILE_TIME_FLAG;
        } else {
            self.flags &= !COMPUTED_COMPILE_TIME_FLAG;
        }
    }

    fn set_computed_variable_computed(&mut self, on: bool) {
        if on {
            self.flags |= COMPUTED_VARIABLE_COMPUTED_FLAG;
        } else {
            self.flags &= !COMPUTED_VARIABLE_COMPUTED_FLAG;
        }
    }

    /// Cached computed value (Java `computedValue`).
    #[must_use]
    pub fn computed_value(&self) -> Option<ItemId> {
        self.computed_value
    }

    /// Cached computed result (Java `computedResult`).
    #[must_use]
    pub fn computed_result(&self) -> Option<&EcmaValue> {
        self.computed_result.as_ref()
    }

    /// Whether the computed value was compile-time
    /// (Java `computedCompiletime`).
    #[must_use]
    pub fn computed_compiletime(&self) -> bool {
        self.flags & COMPUTED_COMPILE_TIME_FLAG != 0
    }

    /// Whether the computed value is variable-computed
    /// (Java `computedVariableComputed`).
    #[must_use]
    pub fn computed_variable_computed(&self) -> bool {
        self.flags & COMPUTED_VARIABLE_COMPUTED_FLAG != 0
    }

    /// Sets the simple-value flag (Java `setSimple`).
    pub fn set_simple(&mut self, value: bool) {
        if value {
            self.flags |= IS_SIMPLE_FLAG;
        } else {
            self.flags &= !IS_SIMPLE_FLAG;
        }
    }
}

impl GraphTargetItem for GetVariableActionItem {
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
        visitor.visit(self.name);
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
        ret.extend(with_item(self.name, |item| item.get_needed_sources()).unwrap_or_default());
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let name_rc = must_rc(self.name);
        let direct = name_rc.as_any().downcast_ref::<DirectValueActionItem>();
        if direct.is_some() && self.print_obfuscated_name {
            let text = direct.map_or_default(|item| item.to_string_no_quotes(local_data));
            let printed = print_identifier(&text);
            return ItemTokens::as2_expr(ItemTokens::as2_parsed(&printed));
        }
        let valid_string_name = direct.is_some_and(|item| {
            item.is_string()
                && (self.print_obfuscated_name
                    || is_valid_name(&item.to_string_no_quotes(local_data), &["this", "super"]))
        });
        if valid_string_name {
            strip_quotes_tokens(&**must_rc(self.name), local_data)
        } else {
            let arg = with_item(self.name, |item| {
                item.tokens_try_with(self.name, local_data, "", false)
                    .expr_as2()
            })
            .unwrap_or_else(|| As2Expr::placeholder(String::new()));
            ItemTokens::as2_expr(As2Spanned::new(
                As2Span::default(),
                As2ExprKind::Call {
                    name: Box::new(As2Expr::ident("eval")),
                    args: vec![arg],
                },
            ))
        }
    }

    fn is_variable_computed(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<GetVariableActionItem>()
            .is_some_and(|other_item| {
                with_item(self.name, |item| {
                    item.item_equals(&must_rc(other_item.name))
                })
                .unwrap_or_default()
            })
    }

    fn value_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<GetVariableActionItem>()
            .is_some_and(|other_item| objects_value_equals(self.name, other_item.name))
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl ActionItem for GetVariableActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for GetVariableActionItem {
    fn is_simple_value(&self) -> bool {
        self.flags & IS_SIMPLE_FLAG != 0
    }
}
