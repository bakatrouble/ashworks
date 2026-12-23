// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.CommentItem`: comment item.

use std::any::Any;

use ash_ast::as2::ast::StatementKind as As2StatementKind;
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};
use ash_ast::as3::ast::{Stmt as As3Stmt, StmtKind as As3StmtKind};

use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::item_tokens::shared_is_as3;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Comment item (Java `CommentItem`).
#[derive(Debug)]
pub struct CommentItem {
    base: TargetBase,
    comment_lines: Vec<Option<String>>,
}

impl CommentItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            comment_lines: self.comment_lines.clone(),
        }
    }
}

impl CommentItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            comment_lines: self.comment_lines.clone(),
        }
    }
}

impl CommentItem {
    /// Constructs from one comment line (Java single-String constructor).
    pub fn new(comment: impl Into<String>) -> Self {
        Self::from_lines(vec![Some(comment.into())])
    }

    /// Constructs from comment lines (Java array constructor;
    /// `None` lines are skipped when printing, as in Java).
    #[must_use]
    pub fn from_lines(comment_lines: Vec<Option<String>>) -> Self {
        Self {
            base: TargetBase::new(None, None, None, NOPRECEDENCE, None),
            comment_lines,
        }
    }

    /// Comment lines (Java `getCommentLines()`).
    #[must_use]
    pub fn get_comment_lines(&self) -> &[Option<String>] {
        &self.comment_lines
    }
}

impl SimpleValue for CommentItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl CommentItem {
    fn comment_payload(&self) -> String {
        let lines: Vec<&String> = self
            .comment_lines
            .iter()
            .filter_map(|line| line.as_ref())
            .collect();
        if lines.len() == 1 {
            format!("// {}", lines[0])
        } else if lines.is_empty() {
            "/*".to_string()
        } else {
            use std::fmt::Write as _;
            let mut out = String::from("/*");
            for line in lines {
                let _ = write!(out, "\n{line}");
            }
            out.push_str("\n*/");
            out
        }
    }
}

impl GraphTargetItem for CommentItem {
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
        let payload = self.comment_payload();
        if shared_is_as3(self.base().dialect.as_deref(), local_data) {
            ItemTokens::as3_stmt(As3Stmt::new(As3StmtKind::Comment(payload)))
        } else {
            ItemTokens::as2_stmt(As2Spanned::new(
                As2Span::default(),
                As2StatementKind::Comment(payload),
            ))
        }
    }

    fn is_empty(&self) -> bool {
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
    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}
