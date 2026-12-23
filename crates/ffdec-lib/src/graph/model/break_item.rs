// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.BreakItem`.
//!
//! `label_required` is mutated by `appendTo` in Java (nul-writer
//! measuring pass, dropped here: no production caller ran the
//! pass and IR loop propagation resolves labels); `Cell<bool>`
//! preserves the Java mutation shape through `&self`.

use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use ash_ast::as2::ast::StatementKind as As2StatementKind;
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};
use ash_ast::as3::ast::{Stmt as As3Stmt, StmtKind as As3StmtKind};

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::item_tokens::shared_is_as3;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Break statement (Java `BreakItem`).
#[derive(Debug)]
pub struct BreakItem {
    base: TargetBase,
    /// Loop id (Java `loopId`).
    pub loop_id: i64,
    label_required: Cell<bool>,
    /// Placed at the end of the script/function (Java
    /// `isScriptEnd`).
    pub is_script_end: bool,
}

impl BreakItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            loop_id: self.loop_id,
            label_required: self.label_required.clone(),
            is_script_end: self.is_script_end,
        }
    }
}

impl BreakItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            loop_id: self.loop_id,
            label_required: self.label_required.clone(),
            is_script_end: self.is_script_end,
        }
    }
}

impl BreakItem {
    /// Constructs a break item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        loop_id: i64,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, NOPRECEDENCE, None),
            loop_id,
            label_required: Cell::new(false),
            is_script_end: false,
        }
    }

    /// Whether a label is required (Java `labelRequired`).
    pub fn label_required(&self) -> bool {
        self.label_required.get()
    }

    fn dialect_allows_multilevel(&self) -> bool {
        // Java dereferences dialect in the labelRequired branches
        // (NPE when null); Rust treats a missing dialect as
        // not-allowing (the AS2 dialect returns false there).
        self.base
            .dialect
            .as_ref()
            .is_some_and(|dialect| dialect.does_allow_multilevel_breaks())
    }
}

impl SimpleValue for BreakItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl BreakItem {
    fn tokens_fragment(&self, local_data: &LocalData) -> ItemTokens {
        // Structural break/return statement (stmt fragments
        // render their own `;`, so `needs_semicolon` is false).
        if shared_is_as3(self.base().dialect.as_deref(), local_data) {
            let kind = if self.label_required.get()
                && !self.dialect_allows_multilevel()
                && self.is_script_end
            {
                As3StmtKind::Return {
                    expr: None,
                    span: ash_ast::as3::Span::ZERO,
                }
            } else if self.label_required.get() {
                As3StmtKind::Break {
                    label: Some(ash_ids::Symbol::intern(&format!("loop{}", self.loop_id))),
                    span: ash_ast::as3::Span::ZERO,
                }
            } else {
                As3StmtKind::Break {
                    label: None,
                    span: ash_ast::as3::Span::ZERO,
                }
            };
            ItemTokens::as3_stmt(As3Stmt::new(kind))
        } else {
            let kind = if self.label_required.get()
                && !self.dialect_allows_multilevel()
                && self.is_script_end
            {
                As2StatementKind::Return(Vec::new())
            } else if self.label_required.get() {
                As2StatementKind::Break(Some(format!("loop{}", self.loop_id)))
            } else {
                As2StatementKind::Break(None)
            };
            ItemTokens::as2_stmt(As2Spanned::new(As2Span::default(), kind))
        }
    }
}

impl GraphTargetItem for BreakItem {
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
        self.tokens_fragment(local_data)
    }

    fn needs_semicolon(&self) -> bool {
        // Placeholder stmt fragments render their own `;`.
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
