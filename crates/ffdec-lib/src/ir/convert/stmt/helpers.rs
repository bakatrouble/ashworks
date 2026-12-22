// SPDX-License-Identifier: LGPL-3.0-or-later
//! Statement-conversion helpers (split from `stmt/mod.rs`).

use super::{
    Catch, ConvertCtx, DefineLocalActionItem, DirectValueActionItem, ExprKind, ExprRef,
    PostDecrementActionItem, PostIncrementActionItem, Rc, ScriptEndItem, SetMemberActionItem,
    SetPropertyActionItem, SetTypeActionItem, SetVariableActionItem, Stmt, StoreRegisterActionItem,
    TryActionItem, WithAvm2Item, WithEndAvm2Item, convert_expr, convert_stmt, has_children,
    is_valid_name, print_identifier,
};

/// Wait-action store size of an if-frame-loaded item
/// (`ActionWaitForFrame::getStoreSize`; frame-loaded
/// triple check segment data).
pub(super) fn frame_loaded_store_size(item: crate::graph::item_arena::ItemId) -> Option<i32> {
    let src = crate::graph::item_arena::with_item(item, |item| item.base().src).flatten()?;
    let src_rc = crate::graph::unit_arena::must_source_rc(src);
    let src_any = src_rc.source_as_any();
    src_any
        .downcast_ref::<crate::flash::action::swf3::ActionWaitForFrame>()
        .map(crate::flash::action::special::ActionStore::get_store_size)
        .or_else(|| {
            src_any
                .downcast_ref::<crate::flash::action::swf4::wait::ActionWaitForFrame2>()
                .map(crate::flash::action::special::ActionStore::get_store_size)
        })
}

pub(super) fn strip_quotes_expr(
    ctx: &mut ConvertCtx<'_>,
    item_id: crate::graph::item_arena::ItemId,
) -> ExprRef {
    let item_rc = crate::graph::unit_arena::must_rc(item_id);
    let item = &**item_rc;
    if let Some(d) = item.as_any().downcast_ref::<DirectValueActionItem>()
        && d.is_string()
    {
        return crate::ir::Expr::at(
            ExprKind::NameExpr {
                text: std::rc::Rc::from(d.get_as_string().unwrap_or_default().as_str()),
                name: None,
                namespace: None,
            },
            item.get_line(),
        );
    }
    convert_expr(ctx, item_id)
}

pub(super) fn set_type_object(
    item_id: crate::graph::item_arena::ItemId,
) -> Option<crate::graph::item_arena::ItemId> {
    crate::graph::item_arena::with_item(item_id, |item| {
        let any = item.as_any();
        if let Some(v) = any.downcast_ref::<StoreRegisterActionItem>() {
            return Some(v.get_object());
        }
        if let Some(v) = any.downcast_ref::<SetVariableActionItem>() {
            return Some(v.get_object());
        }
        if let Some(v) = any.downcast_ref::<SetMemberActionItem>() {
            return Some(v.get_object());
        }
        if let Some(v) = any.downcast_ref::<SetPropertyActionItem>() {
            return Some(v.get_object());
        }
        if let Some(v) = any.downcast_ref::<DefineLocalActionItem>() {
            return Some(v.get_object());
        }
        if let Some(v) = any.downcast_ref::<PostIncrementActionItem>() {
            return Some(v.get_object());
        }
        if let Some(v) = any.downcast_ref::<PostDecrementActionItem>() {
            return Some(v.get_object());
        }
        None
    })
    .flatten()
}

pub(super) fn no_quotes_text(
    ctx: &mut ConvertCtx<'_>,
    item_id: crate::graph::item_arena::ItemId,
) -> String {
    crate::ir::convert::expr_as2_clauses::no_quotes_text(ctx, item_id)
}

pub(super) fn convert_try(ctx: &mut ConvertCtx<'_>, v: &TryActionItem) -> Vec<Stmt> {
    let Some(arena) = crate::graph::item_arena::current_arena() else {
        return Vec::new();
    };
    let body = v
        .try_commands
        .as_ref()
        .map_or_else(Vec::new, |c| convert_list(ctx, c));
    let mut catches = Vec::new();
    for index in 0..v.catch_exception_names.len() {
        let name_rc = arena.borrow().get_rc(v.catch_exception_names[index]);
        let name_item = &**name_rc;
        let name_text = no_quotes_text(ctx, v.catch_exception_names[index]);
        let var = if name_text.is_empty() {
            TryActionItem::DEFAULT_EXCEPTION_NAME.to_string()
        } else if !is_valid_name(&name_text, &[]) {
            print_identifier(&name_text)
        } else if name_item
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .is_some_and(DirectValueActionItem::is_string)
        {
            name_item
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
                .and_then(DirectValueActionItem::get_as_string)
                .unwrap_or_default()
        } else {
            ctx.render_text(v.catch_exception_names[index])
        };
        let ty = match v.catch_exception_types.get(index) {
            Some(Some(exception_id)) => {
                let _ty_rc = arena.borrow().get_rc(*exception_id);
                no_quotes_text(ctx, *exception_id)
            }
            _ => String::new(),
        };
        let mut scoped = ctx.ld().clone();
        if let Some(scope) = &scoped.as2_class_member_scope {
            scoped.as2_class_member_scope = Some(scope.with_shadowed_name(&name_text));
        }
        let previous = ctx.set_scoped_ld(scoped);
        let catch_body = v
            .catch_commands
            .get(index)
            .map_or_else(Vec::new, |c| convert_list(ctx, c));
        ctx.restore_ld(previous);
        catches.push(Catch {
            var,
            ty,
            body: catch_body,
        });
    }
    let finally = v.finally_commands.as_ref().map(|c| convert_list(ctx, c));
    vec![Stmt::Try {
        body,
        catches,
        finally,
    }]
}

pub(super) fn push_comment(
    ctx: &mut ConvertCtx<'_>,
    out: &mut Vec<Stmt>,
    item: crate::graph::item_arena::ItemId,
) {
    let _ = ctx;
    if let Some(comment) =
        crate::graph::item_arena::with_item(item, |item| item.base().comment.clone())
            .filter(|comment| !comment.is_empty())
    {
        out.push(Stmt::Comment(Rc::from(comment.as_str())));
    }
}

pub(super) fn list_ids(
    ctx: &mut ConvertCtx<'_>,
    items: Option<&[crate::graph::item_arena::ItemId]>,
) -> Vec<Stmt> {
    let Some(ids) = items else {
        return Vec::new();
    };
    if crate::graph::item_arena::current_arena().is_none() {
        return Vec::new();
    }
    convert_list(ctx, ids)
}

pub(super) fn opt_exprs_ids(
    ctx: &mut ConvertCtx<'_>,
    items: Option<&[crate::graph::item_arena::ItemId]>,
) -> Vec<ExprRef> {
    let Some(ids) = items else {
        return Vec::new();
    };
    if crate::graph::item_arena::current_arena().is_none() {
        return Vec::new();
    }
    ids.iter().map(|id| convert_expr(ctx, *id)).collect()
}

/// Counted captured-text statement fallback.
pub(super) fn text_stmt(
    ctx: &mut ConvertCtx<'_>,
    item_id: crate::graph::item_arena::ItemId,
    label: &str,
) -> Stmt {
    let item_rc = crate::graph::unit_arena::must_rc(item_id);
    let item = &**item_rc;
    let rendered = ctx.render_text(item_id);
    ctx.report.fallback_renders += 1;
    if has_children(item_id) {
        *ctx.report
            .opaque_with_children
            .entry(label.to_string())
            .or_default() += 1;
    } else {
        *ctx.report
            .opaque_childless
            .entry(label.to_string())
            .or_default() += 1;
    }
    Stmt::Text(Rc::from(rendered.as_str()), item.needs_semicolon())
}

/// Converts a command list, collecting `with` bodies from
/// the item stream (`WithAvm2Item` opens, `WithEndAvm2Item`
/// closes), and attaching trailing command comments.
pub(crate) fn convert_list(
    ctx: &mut ConvertCtx<'_>,
    items: &[crate::graph::item_arena::ItemId],
) -> Vec<Stmt> {
    let mut out: Vec<Stmt> = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let item_rc = crate::graph::unit_arena::must_rc(items[i]);
        let item = &**item_rc;
        if let Some(with_item) = item.as_any().downcast_ref::<WithAvm2Item>() {
            let mut body: Vec<crate::graph::item_arena::ItemId> = Vec::new();
            let mut depth = 1usize;
            let mut j = i + 1;
            while j < items.len() {
                let next_rc = crate::graph::unit_arena::must_rc(items[j]);
                let next = &**next_rc;
                if next.as_any().downcast_ref::<WithAvm2Item>().is_some() {
                    depth += 1;
                } else if next.as_any().downcast_ref::<WithEndAvm2Item>().is_some() {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                body.push(items[j]);
                j += 1;
            }
            let mut body_stmts = convert_list(ctx, &with_item.items);
            body_stmts.extend(convert_list(ctx, &body));
            out.push(Stmt::With {
                target: convert_expr(ctx, with_item.scope),
                body: body_stmts,
            });
            ctx.report.converted_stmts += 1;
            push_comment(ctx, &mut out, items[i]);
            i = if j < items.len() { j + 1 } else { j };
            continue;
        }
        if item.as_any().downcast_ref::<WithEndAvm2Item>().is_some() {
            i += 1;
            continue;
        }
        let stmts = convert_stmt(ctx, items[i]);
        ctx.report.converted_stmts += stmts.len();
        out.extend(stmts);
        push_comment(ctx, &mut out, items[i]);
        i += 1;
    }
    out
}

/// Converts a list the way `Graph.graphToString` does (trailing
/// `ScriptEndItem` excluded).
pub(crate) fn convert_trimmed(
    ctx: &mut ConvertCtx<'_>,
    items: &[crate::graph::item_arena::ItemId],
) -> Vec<Stmt> {
    let mut len = items.len();
    if items.last().is_some_and(|last| {
        crate::graph::unit_arena::must_rc(*last)
            .as_any()
            .downcast_ref::<ScriptEndItem>()
            .is_some()
    }) {
        len -= 1;
    }
    convert_list(ctx, &items[..len])
}

/// Collects temp reads/definitions in a captured
/// declaration assignment subtree (mirrors the legacy
/// `collectTempReads` / nested-set-temporary walks over
/// `visitChildren`).
pub(in crate::ir::convert) fn collect_captured_temps(
    item: crate::graph::item_arena::ItemId,
) -> (Vec<i32>, Vec<i32>) {
    struct Collector {
        reads: Vec<i32>,
        defs: Vec<i32>,
    }
    impl crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface for Collector {
        fn visit(&mut self, visited: crate::graph::item_arena::ItemId) -> bool {
            let visited_rc = crate::graph::unit_arena::must_rc(visited);
            let temp_idx = crate::graph::model::has_temp_index::temp_index_of(visited);
            let visited = &**visited_rc;
            if let Some(st) = visited
                .as_any()
                .downcast_ref::<crate::graph::model::set_temporary_item::SetTemporaryItem>(
            ) {
                if !self.defs.contains(&st.temp_index) {
                    self.defs.push(st.temp_index);
                }
            } else if let Some(idx) = temp_idx {
                self.reads.push(idx);
            }
            visited.visit_children(&mut *self);
            true
        }
    }
    use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface as _;
    let mut collector = Collector {
        reads: Vec::new(),
        defs: Vec::new(),
    };
    collector.visit(item);
    (collector.reads, collector.defs)
}

/// Recorded statements of an IR-only carrier item
/// (step-7 flip bridge; see `convert_stmt`).
pub(crate) fn carrier_stmts(
    item: crate::graph::item_arena::ItemId,
) -> Option<Vec<crate::ir::Stmt>> {
    crate::graph::item_arena::with_item(item, |item| {
        item.as_any()
            .downcast_ref::<crate::graph::model::ir_only_item::IrOnlyItem>()
            .and_then(|carrier| carrier.recorded_stmts.clone())
    })
    .flatten()
}
