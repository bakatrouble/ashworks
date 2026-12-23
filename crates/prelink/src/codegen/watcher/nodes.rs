//! Per-segment watcher construction lines for WatcherSetupUtil
//! (`WatcherSetupUtil.vm` node arms), as AST statements.

use ash_ast::as3::ast::{Expr, ExprKind, FunctionDef, FunctionSig, Stmt, TypeRef};

use super::super::emit::{assign, ident, index_expr, new_call, quoted, ret, snippet_expr};
use super::segments::{
    ae_expr, bindings_array, classpw_node_line, fr_node_line, repcomp_node_line, seg_events,
    seg_is_classpw, seg_is_fr, seg_is_repcomp, seg_is_repitem, seg_is_static, seg_is_suppressed,
    seg_static,
};

fn watchers_slot(id: usize) -> Expr {
    index_expr(ident("watchers"), Expr::number(id.to_string()))
}

fn assign_watcher(id: usize, value: Expr) -> Stmt {
    assign(watchers_slot(id), value)
}

fn new_watcher(class: &str, args: Vec<Expr>) -> Expr {
    new_call(Expr::dotted(class), args)
}

/// One explicit-id watcher node: Java watcher id, parent node
/// index, base segment (explicit `:id` suffix stripped), and the
/// binding ids listening on it in encounter order.
pub(super) struct ExplicitNode {
    pub(super) id: usize,
    pub(super) parent: Option<usize>,
    pub(super) seg: String,
    pub(super) bids: Vec<usize>,
}

fn array_element_anon(expr: &str) -> Expr {
    Expr::spanless(ExprKind::Function(Box::new(
        FunctionDef::new(
            None,
            FunctionSig::new(Vec::new(), Some(TypeRef::any_spanless())),
        )
        .with_statements(vec![ret(Some(snippet_expr(&ae_expr(expr))))]),
    )))
}

/// One explicit-id watcher construction line.
pub(super) fn explicit_node(
    node: &ExplicitNode,
    parent_id: Option<usize>,
    main_class: &str,
) -> Option<Stmt> {
    // Suppressed watchers write no construction (their id is only
    // consumed, `PropertyWatcher.java:98-101`).
    if seg_is_suppressed(&node.seg) {
        return None;
    }
    let id = node.id;
    if seg_is_repcomp(&node.seg) {
        return repcomp_node_line(id, &node.seg, &node.bids);
    }
    if seg_is_repitem(&node.seg) {
        // `writeRepeaterItemWatcher` (`WatcherSetupUtil.vm:150-152`).
        let parent = parent_id.unwrap_or(0);
        return Some(assign_watcher(
            id,
            new_watcher(
                "mx.binding.RepeaterItemWatcher",
                vec![watchers_slot(parent)],
            ),
        ));
    }
    if seg_is_fr(&node.seg) {
        return fr_node_line(
            id,
            &node.seg,
            node.bids.first().copied().unwrap_or(0),
            node.parent.is_some(),
        );
    }
    if seg_is_classpw(&node.seg) {
        return classpw_node_line(id, &node.seg, &node.bids, node.parent.is_some(), main_class);
    }
    if seg_is_static(&node.seg) {
        let (class, name, events) = seg_static(&node.seg)?;
        // `WatcherSetupUtil.vm:133-141`: the static getter is
        // passed only with no parent and no (other) class name —
        // a document-class static (`class == main_class`) keeps it.
        let getter = if node.parent.is_some() || class.as_deref().is_some_and(|c| c != main_class) {
            Expr::null()
        } else {
            ident("staticPropertyGetter")
        };
        let listeners = bindings_array(&node.bids);
        return Some(assign_watcher(
            id,
            new_watcher(
                "mx.binding.StaticPropertyWatcher",
                vec![quoted(&name), events, listeners, getter],
            ),
        ));
    }
    if let Some(expr) = node.seg.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let anon = array_element_anon(expr);
        let listeners = bindings_array(&node.bids);
        return Some(assign_watcher(
            id,
            new_watcher(
                "mx.binding.ArrayElementWatcher",
                vec![ident("target"), anon, listeners],
            ),
        ));
    }
    if node.seg.split_once('@').is_some_and(|(_, ev)| ev == "xml") {
        let name = node.seg.split('@').next().unwrap_or("");
        let listeners = bindings_array(&node.bids);
        return Some(assign_watcher(
            id,
            new_watcher("mx.binding.XMLWatcher", vec![quoted(name), listeners]),
        ));
    }
    let (name, events) = seg_events(&node.seg);
    let getter = if node.parent.is_none() {
        ident("propertyGetter")
    } else {
        Expr::null()
    };
    let listeners = bindings_array(&node.bids);
    Some(assign_watcher(
        id,
        new_watcher(
            "mx.binding.PropertyWatcher",
            vec![quoted(&name), events, listeners, getter],
        ),
    ))
}

/// One legacy (sequential-id) watcher construction line.
pub(super) fn legacy_watch_node(
    bid: usize,
    pos: usize,
    id: usize,
    parent: usize,
    seg: &str,
    main_class: &str,
) -> Option<Stmt> {
    if seg_is_suppressed(seg) {
        return None;
    }
    if seg_is_repcomp(seg) {
        return repcomp_node_line(id, seg, &[bid]);
    }
    if seg_is_repitem(seg) {
        return Some(assign_watcher(
            id,
            new_watcher(
                "mx.binding.RepeaterItemWatcher",
                vec![watchers_slot(parent)],
            ),
        ));
    }
    if seg_is_fr(seg) {
        return fr_node_line(id, seg, bid, pos > 0);
    }
    if seg_is_classpw(seg) {
        return classpw_node_line(id, seg, &[bid], pos > 0, main_class);
    }
    if seg_is_static(seg) {
        let (class, name, events) = seg_static(seg)?;
        let getter = if pos == 0 && (class.is_none() || class.as_deref() == Some(main_class)) {
            ident("staticPropertyGetter")
        } else {
            Expr::null()
        };
        let listeners = bindings_array(&[bid]);
        return Some(assign_watcher(
            id,
            new_watcher(
                "mx.binding.StaticPropertyWatcher",
                vec![quoted(&name), events, listeners, getter],
            ),
        ));
    }
    if let Some(expr) = seg.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let anon = array_element_anon(expr);
        let listeners = bindings_array(&[bid]);
        return Some(assign_watcher(
            id,
            new_watcher(
                "mx.binding.ArrayElementWatcher",
                vec![ident("target"), anon, listeners],
            ),
        ));
    }
    if seg.split_once('@').is_some_and(|(_, ev)| ev == "xml") {
        let name = seg.split('@').next().unwrap_or("");
        let listeners = bindings_array(&[bid]);
        return Some(assign_watcher(
            id,
            new_watcher("mx.binding.XMLWatcher", vec![quoted(name), listeners]),
        ));
    }
    let (name, events) = seg_events(seg);
    let getter = if pos == 0 {
        ident("propertyGetter")
    } else {
        Expr::null()
    };
    let listeners = bindings_array(&[bid]);
    Some(assign_watcher(
        id,
        new_watcher(
            "mx.binding.PropertyWatcher",
            vec![quoted(&name), events, listeners, getter],
        ),
    ))
}
