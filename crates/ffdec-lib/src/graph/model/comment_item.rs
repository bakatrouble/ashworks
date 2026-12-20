// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.CommentItem`: comment item.

use std::any::Any;

use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Comment item (Java `CommentItem`).
#[derive(Debug, Clone)]
pub struct CommentItem {
    base: TargetBase,
    comment_lines: Vec<Option<String>>,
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

impl GraphTargetItem for CommentItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }
    fn base(&self) -> &TargetBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut acc = ItemTokens::empty(crate::graph::item_tokens::shared_is_as3(
            self.base().dialect.as_deref(),
            local_data,
        ));
        let present = self.comment_lines.iter().filter(|l| l.is_some()).count();
        if present == 1 {
            acc.push_literal("// ");
        } else {
            acc.push_literal("/* ");
        }
        let last = self.comment_lines.len().saturating_sub(1);
        for (i, line) in self.comment_lines.iter().enumerate() {
            if let Some(line) = line {
                acc.push_literal(line);
                if i != last {
                    acc.push();
                }
            }
        }
        if present > 1 {
            acc.push_literal(" */");
        }
        acc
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
    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }
    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }
}
