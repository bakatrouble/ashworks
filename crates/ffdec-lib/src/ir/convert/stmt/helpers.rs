// SPDX-License-Identifier: LGPL-3.0-or-later
//! Statement-conversion helpers (split from `stmt/mod.rs`).

use super::{
    Catch, ConvertCtx, DefineLocalActionItem, DirectValueActionItem, ExprKind, ExprRef,
    GraphTargetItem, PostDecrementActionItem, PostIncrementActionItem, Rc, ScriptEndItem,
    SetMemberActionItem, SetPropertyActionItem, SetTypeActionItem, SetVariableActionItem, Stmt,
    StoreRegisterActionItem, TryActionItem, WithAvm2Item, WithEndAvm2Item, convert_expr,
    convert_stmt, has_children, is_valid_name, print_identifier,
};

/// Wait-action store size of an if-frame-loaded item
/// (`ActionWaitForFrame::getStoreSize`; frame-loaded
/// triple check segment data).
pub(super) fn frame_loaded_store_size(item: &dyn GraphTargetItem) -> Option<i32> {
    let src = item.base().src.as_ref()?;
    let src_rc = crate::graph::unit_arena::must_source_rc(*src);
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

pub(super) fn strip_quotes_expr(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> ExprRef {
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
    convert_expr(ctx, item)
}

pub(super) fn set_type_object(item: &dyn GraphTargetItem) -> Option<Box<dyn GraphTargetItem>> {
    let any = item.as_any();
    if let Some(v) = any.downcast_ref::<StoreRegisterActionItem>() {
        return Some(crate::graph::item_arena::clone_id(v.get_object()));
    }
    if let Some(v) = any.downcast_ref::<SetVariableActionItem>() {
        return Some(crate::graph::item_arena::clone_id(v.get_object()));
    }
    if let Some(v) = any.downcast_ref::<SetMemberActionItem>() {
        return Some(crate::graph::item_arena::clone_id(v.get_object()));
    }
    if let Some(v) = any.downcast_ref::<SetPropertyActionItem>() {
        return Some(crate::graph::item_arena::clone_id(v.get_object()));
    }
    if let Some(v) = any.downcast_ref::<DefineLocalActionItem>() {
        return Some(crate::graph::item_arena::clone_id(v.get_object()));
    }
    if let Some(v) = any.downcast_ref::<PostIncrementActionItem>() {
        return Some(crate::graph::item_arena::clone_id(v.get_object()));
    }
    if let Some(v) = any.downcast_ref::<PostDecrementActionItem>() {
        return Some(crate::graph::item_arena::clone_id(v.get_object()));
    }
    None
}

pub(super) fn no_quotes_text(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> String {
    crate::ir::convert::expr_as2_clauses::no_quotes_text(ctx, item)
}

pub(super) fn convert_try(ctx: &mut ConvertCtx<'_>, v: &TryActionItem) -> Vec<Stmt> {
    let Some(arena) = crate::graph::item_arena::current_arena() else {
        return Vec::new();
    };
    let refs = |ids: &[crate::graph::item_arena::ItemId]| -> Vec<crate::graph::item_arena::ItemRc> {
        ids.iter().map(|id| arena.borrow().get_rc(*id)).collect()
    };
    let body = v.try_commands.as_ref().map_or_else(Vec::new, |c| {
        convert_list(ctx, &refs(c).iter().map(|rc| &***rc).collect::<Vec<_>>())
    });
    let mut catches = Vec::new();
    for index in 0..v.catch_exception_names.len() {
        let name_rc = arena.borrow().get_rc(v.catch_exception_names[index]);
        let name_item = &**name_rc;
        let name_text = no_quotes_text(ctx, name_item);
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
            ctx.render_text(name_item)
        };
        let ty = match v.catch_exception_types.get(index) {
            Some(Some(exception_id)) => {
                let ty_rc = arena.borrow().get_rc(*exception_id);
                no_quotes_text(ctx, &**ty_rc)
            }
            _ => String::new(),
        };
        let mut scoped = ctx.ld().clone();
        if let Some(scope) = &scoped.as2_class_member_scope {
            scoped.as2_class_member_scope = Some(scope.with_shadowed_name(&name_text));
        }
        let previous = ctx.set_scoped_ld(scoped);
        let catch_body = v.catch_commands.get(index).map_or_else(Vec::new, |c| {
            convert_list(ctx, &refs(c).iter().map(|rc| &***rc).collect::<Vec<_>>())
        });
        ctx.restore_ld(previous);
        catches.push(Catch {
            var,
            ty,
            body: catch_body,
        });
    }
    let finally = v
        .finally_commands
        .as_ref()
        .map(|c| convert_list(ctx, &refs(c).iter().map(|rc| &***rc).collect::<Vec<_>>()));
    vec![Stmt::Try {
        body,
        catches,
        finally,
    }]
}

pub(super) fn push_comment(
    ctx: &mut ConvertCtx<'_>,
    out: &mut Vec<Stmt>,
    item: &dyn GraphTargetItem,
) {
    let _ = ctx;
    if !item.base().comment.is_empty() {
        out.push(Stmt::Comment(Rc::from(item.base().comment.as_str())));
    }
}

pub(super) fn list_ids(
    ctx: &mut ConvertCtx<'_>,
    items: Option<&[crate::graph::item_arena::ItemId]>,
) -> Vec<Stmt> {
    let Some(ids) = items else {
        return Vec::new();
    };
    let Some(arena) = crate::graph::item_arena::current_arena() else {
        return Vec::new();
    };
    let rcs: Vec<crate::graph::item_arena::ItemRc> =
        ids.iter().map(|id| arena.borrow().get_rc(*id)).collect();
    let refs: Vec<&dyn GraphTargetItem> = rcs.iter().map(|rc| &***rc).collect();
    convert_list(ctx, &refs)
}

pub(super) fn opt_exprs_ids(
    ctx: &mut ConvertCtx<'_>,
    items: Option<&[crate::graph::item_arena::ItemId]>,
) -> Vec<ExprRef> {
    let Some(ids) = items else {
        return Vec::new();
    };
    let Some(arena) = crate::graph::item_arena::current_arena() else {
        return Vec::new();
    };
    ids.iter()
        .map(|id| {
            let rc = arena.borrow().get_rc(*id);
            convert_expr(ctx, &**rc)
        })
        .collect()
}

/// Counted captured-text statement fallback.
pub(super) fn text_stmt(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem, label: &str) -> Stmt {
    let rendered = ctx.render_text(item);
    ctx.report.fallback_renders += 1;
    if has_children(item) {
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
pub(crate) fn convert_list(ctx: &mut ConvertCtx<'_>, items: &[&dyn GraphTargetItem]) -> Vec<Stmt> {
    let mut out: Vec<Stmt> = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let item = items[i];
        if let Some(with_item) = item.as_any().downcast_ref::<WithAvm2Item>() {
            let mut body: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            let mut depth = 1usize;
            let mut j = i + 1;
            while j < items.len() {
                let next = items[j];
                if next.as_any().downcast_ref::<WithAvm2Item>().is_some() {
                    depth += 1;
                } else if next.as_any().downcast_ref::<WithEndAvm2Item>().is_some() {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                body.push(items[j].clone_box());
                j += 1;
            }
            let item_rcs: Vec<crate::graph::item_arena::ItemRc> = with_item
                .items
                .iter()
                .map(|id| crate::graph::unit_arena::must_rc(*id))
                .collect();
            let mut body_stmts =
                convert_list(ctx, &item_rcs.iter().map(|rc| &***rc).collect::<Vec<_>>());
            body_stmts.extend(convert_list(
                ctx,
                &body
                    .iter()
                    .map(std::convert::AsRef::as_ref)
                    .collect::<Vec<_>>(),
            ));
            out.push(Stmt::With {
                target: convert_expr(ctx, &**crate::graph::unit_arena::must_rc(with_item.scope)),
                body: body_stmts,
            });
            ctx.report.converted_stmts += 1;
            push_comment(ctx, &mut out, item);
            i = if j < items.len() { j + 1 } else { j };
            continue;
        }
        if item.as_any().downcast_ref::<WithEndAvm2Item>().is_some() {
            i += 1;
            continue;
        }
        let stmts = convert_stmt(ctx, item);
        ctx.report.converted_stmts += stmts.len();
        out.extend(stmts);
        push_comment(ctx, &mut out, item);
        i += 1;
    }
    out
}

/// Converts a list the way `Graph.graphToString` does (trailing
/// `ScriptEndItem` excluded).
pub(crate) fn convert_trimmed(
    ctx: &mut ConvertCtx<'_>,
    items: &[&dyn GraphTargetItem],
) -> Vec<Stmt> {
    let mut len = items.len();
    if items
        .last()
        .is_some_and(|last| last.as_any().downcast_ref::<ScriptEndItem>().is_some())
    {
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
            let visited = &**visited_rc;
            if let Some(st) = visited
                .as_any()
                .downcast_ref::<crate::graph::model::set_temporary_item::SetTemporaryItem>(
            ) {
                if !self.defs.contains(&st.temp_index) {
                    self.defs.push(st.temp_index);
                }
            } else if let Some(idx) = crate::graph::model::has_temp_index::temp_index_of(visited) {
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
    item: &dyn crate::graph::graph_target_item::GraphTargetItem,
) -> Option<Vec<crate::ir::Stmt>> {
    let carrier = item
        .as_any()
        .downcast_ref::<crate::graph::model::ir_only_item::IrOnlyItem>()?;
    carrier.recorded_stmts.clone()
}
