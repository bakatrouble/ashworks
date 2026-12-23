// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.ScriptEndItem`.

use std::any::Any;

use std::rc::Rc;

use ash_ast::as2::ast::StatementKind as As2StatementKind;
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};
use ash_ast::as3::ast::{Stmt as As3Stmt, StmtKind as As3StmtKind};

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::item_tokens::shared_is_as3;
use crate::graph::model::exit_item::ExitItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Script end item (Java `ScriptEndItem`).
#[derive(Debug)]
pub struct ScriptEndItem {
    base: TargetBase,
}

impl ScriptEndItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
        }
    }
}

impl ScriptEndItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
        }
    }
}

impl ScriptEndItem {
    /// Constructs a script end item (Java constructor).
    #[must_use]
    pub fn new(dialect: Option<Rc<dyn GraphTargetDialect>>) -> Self {
        Self {
            base: TargetBase::new(dialect, None, None, NOPRECEDENCE, None),
        }
    }
}

impl SimpleValue for ScriptEndItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl ExitItem for ScriptEndItem {}

impl GraphTargetItem for ScriptEndItem {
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
        if shared_is_as3(self.base().dialect.as_deref(), local_data) {
            ItemTokens::as3_stmt(As3Stmt::new(As3StmtKind::Return {
                expr: None,
                span: ash_ast::as3::Span::ZERO,
            }))
        } else {
            ItemTokens::as2_stmt(As2Spanned::new(
                As2Span::default(),
                As2StatementKind::Return(Vec::new()),
            ))
        }
    }

    fn needs_semicolon(&self) -> bool {
        false
    }

    fn is_empty(&self) -> bool {
        false
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}
