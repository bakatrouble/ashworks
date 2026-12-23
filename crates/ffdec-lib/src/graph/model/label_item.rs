// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.LabelItem`.

use std::any::Any;

use std::rc::Rc;

use ash_ast::as2::ast::Statement as As2Statement;
use ash_ast::as3::ast::{Stmt as As3Stmt, StmtKind as As3StmtKind};

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::item_tokens::shared_is_as3;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Label item (Java `LabelItem`).
#[derive(Debug)]
pub struct LabelItem {
    base: TargetBase,
    /// Label name (Java `labelName`).
    pub label_name: String,
}

impl LabelItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            label_name: self.label_name.clone(),
        }
    }
}

impl LabelItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            label_name: self.label_name.clone(),
        }
    }
}

impl LabelItem {
    /// Constructs a label item (Java constructor).
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        label_name: impl Into<String>,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, PRECEDENCE_PRIMARY, None),
            label_name: label_name.into(),
        }
    }
}

impl SimpleValue for LabelItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl GraphTargetItem for LabelItem {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
    fn get_through_not_compilable<'a>(&self, self_id: ItemId) -> Option<ItemId> {
        Some(self_id)
    }
    fn base(&self) -> &TargetBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }
    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        // Placeholder statement (no bare-label node form);
        // the legacy `name:` text rides as payload.
        let text = format!("{}:", self.label_name);
        if shared_is_as3(self.base().dialect.as_deref(), local_data) {
            ItemTokens::as3_stmt(As3Stmt::new(As3StmtKind::Placeholder(text)))
        } else {
            ItemTokens::as2_stmt(As2Statement::placeholder(text))
        }
    }

    fn needs_new_line(&self) -> bool {
        false
    }
    fn needs_semicolon(&self) -> bool {
        false
    }
    fn has_return_value(&self) -> bool {
        false
    }
    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }
    // getResult() = Java null (trait default).

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}
