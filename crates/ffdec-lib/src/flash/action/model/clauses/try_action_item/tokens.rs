// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphTargetItem` impl for `TryActionItem` (split
//! from `mod` for the layout limit).

use ash_ast::as2::ast::{
    Catch as As2Catch, Expr as As2Expr, Statement as As2Statement,
    StatementKind as As2StatementKind, TryCatch as As2TryCatch,
};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{LocalDataParts, RenderState, SharedContext};

use super::super::super::action_item::{
    append_no_quotes_tokens, is_valid_name, print_identifier, strip_quotes_tokens,
    to_string_no_quotes,
};
use super::TryActionItem;
use crate::graph::graph_target_item::TargetBase;
use crate::graph::graph_target_item::{block_tokens_ids, semicoloned_tokens};
use crate::graph::item_arena::ItemArena;
use crate::graph::type_item::TypeItem;

/// Legacy multi-catch-all text form (the AST has one
/// catch-all slot; the token printer prints every clause).
fn legacy_try_tokens(
    try_tokens: &ItemTokens,
    records: &[(String, Option<String>, ItemTokens, Vec<As2Statement>)],
    finally_tokens: &ItemTokens,
    show_finally: bool,
) -> ItemTokens {
    use std::fmt::Write as _;
    let mut out = format!("try{}", try_tokens.render_as2());
    for (name_toks, type_name, body_tokens, _) in records {
        let type_toks = type_name
            .as_ref()
            .map_or_else(String::new, |name| format!(":{name}"));
        let body_toks = body_tokens.render_as2();
        let _ = write!(out, " catch({name_toks}{type_toks}) {body_toks}");
    }
    if show_finally {
        let body_toks = finally_tokens.render_as2();
        let _ = write!(out, " finally {body_toks}");
    }
    ItemTokens::as2_expr(As2Expr::placeholder(out))
}

/// Per-command statements for a clause body.
fn command_stmts(
    commands: &[ItemId],
    shared: &SharedContext,
    state: &RenderState,
) -> Vec<As2Statement> {
    commands
        .iter()
        .map(|id| semicoloned_tokens(*id, shared, state).stmt_as2())
        .collect()
}

impl TryActionItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.catch_exception_names {
                visitor.visit(*id);
            }
        }
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in self.catch_exception_types.iter().flatten() {
                visitor.visit(*id);
            }
        }
        if let Some(try_commands) = &self.try_commands
            && let Some(arena) = current_arena()
        {
            let _arena = arena.borrow();
            for id in try_commands {
                visitor.visit(*id);
            }
        }
        for commands in &self.catch_commands {
            if let Some(arena) = current_arena() {
                let _arena = arena.borrow();
                for id in commands {
                    visitor.visit(*id);
                }
            }
        }
        if let Some(finally_commands) = &self.finally_commands
            && let Some(arena) = current_arena()
        {
            let _arena = arena.borrow();
            for id in finally_commands {
                visitor.visit(*id);
            }
        }
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let try_tokens = self.try_commands.as_ref().map_or_else(
            || ItemTokens::empty(false),
            |try_commands| block_tokens_ids(shared, state, try_commands, None),
        );
        let try_body = self
            .try_commands
            .as_ref()
            .map_or_else(Vec::new, |commands| command_stmts(commands, shared, state));
        // First pass: per-catch name/type/body records.
        let mut records: Vec<(String, Option<String>, ItemTokens, Vec<As2Statement>)> = Vec::new();
        for index in 0..self.catch_exception_names.len() {
            let name_item = &self.catch_exception_names[index];
            let (name_text, name_toks): (String, String) = match current_arena() {
                Some(arena) => {
                    let arena = arena.borrow();
                    let item = arena.get(*name_item);
                    let text = to_string_no_quotes(item, shared, state);
                    let toks = if text.is_empty() {
                        Self::DEFAULT_EXCEPTION_NAME.to_string()
                    } else if !is_valid_name(&text, &[]) {
                        print_identifier(&text)
                    } else {
                        strip_quotes_tokens(item, shared, state).render_as2()
                    };
                    (text, toks)
                }
                None => (String::new(), Self::DEFAULT_EXCEPTION_NAME.to_string()),
            };
            let type_name: Option<String> = match self.catch_exception_types.get(index) {
                Some(Some(exception_id)) => current_arena().map(|arena| {
                    append_no_quotes_tokens(arena.borrow().get(*exception_id), shared, state)
                        .render_as2()
                }),
                _ => None,
            };
            let mut owned = LocalDataParts {
                shared: shared.clone(),
                state: state.clone(),
            };
            if let Some(scope) = &owned.shared.as2_class_member_scope {
                owned.shared.as2_class_member_scope = Some(scope.with_shadowed_name(&name_text));
            }
            let body_tokens = self.catch_commands.get(index).map_or_else(
                || ItemTokens::empty(false),
                |commands| block_tokens_ids(&owned.shared, &owned.state, commands, None),
            );
            let body_stmts = self
                .catch_commands
                .get(index)
                .map_or_else(Vec::new, |commands| {
                    command_stmts(commands, &owned.shared, &owned.state)
                });
            records.push((name_toks, type_name, body_tokens, body_stmts));
        }
        let untyped_count = records.iter().filter(|(_, ty, _, _)| ty.is_none()).count();
        let finally_non_empty = self
            .finally_commands
            .as_ref()
            .is_some_and(|commands| !commands.is_empty());
        let finally_tokens = self.finally_commands.as_ref().map_or_else(
            || ItemTokens::empty(false),
            |commands| block_tokens_ids(shared, state, commands, None),
        );
        if untyped_count > 1 {
            // The AST has one catch-all slot; the token
            // printer prints every clause (legacy text).
            return legacy_try_tokens(
                &try_tokens,
                &records,
                &finally_tokens,
                self.catch_exception_names.is_empty() || finally_non_empty,
            );
        }
        let mut typed_catches: Vec<(As2Spanned<String>, As2Catch)> = Vec::new();
        let mut catch_all: Option<As2Catch> = None;
        for (name_toks, type_name, _, body_stmts) in records {
            let lowered = As2Catch {
                name: As2Spanned::new(As2Span::default(), name_toks),
                body: body_stmts,
            };
            match type_name {
                Some(ty) => typed_catches.push((As2Spanned::new(As2Span::default(), ty), lowered)),
                None => catch_all = Some(lowered),
            }
        }
        let finally_body = if self.catch_exception_names.is_empty() || finally_non_empty {
            self.finally_commands
                .as_ref()
                .map_or_else(Vec::new, |commands| command_stmts(commands, shared, state))
        } else {
            Vec::new()
        };
        ItemTokens::as2_stmt(As2Spanned::new(
            As2Span::default(),
            As2StatementKind::Try(As2TryCatch {
                try_body,
                typed_catches,
                catch_all,
                finally: finally_body,
            }),
        ))
    }

    pub(crate) fn needs_semicolon() -> bool {
        false
    }

    pub(crate) fn has_return_value() -> bool {
        false
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}
