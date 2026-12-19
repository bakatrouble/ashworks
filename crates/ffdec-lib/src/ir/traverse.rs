// SPDX-License-Identifier: LGPL-3.0-or-later
//! Statement/expression traversal over the IR (FLEX-282):
//! the one generic sublist/expression walk replacing the
//! legacy `block_subs_mut` / `visit_children*` ladders.
//! Temp-read collection mirrors Java `collectTempReads`
//! (`Graph.java` collectTempReads, ported in
//! `graph/graph/merge_conditionals.rs`): every
//! `HasTempIndex` item except `SetTemporaryItem` itself
//! counts as a read, with the AVM2 `getPrintedChildren`
//! compound-assignment rule applied. Nested set-temporary
//! collection lives in [`super::temp_walk`].

use std::collections::HashSet;
use std::rc::Rc;

use super::{Dialect, ExprKind, ExprRef, Stmt};

impl Stmt {
    /// Direct sublists in print order (Java `Block.getSubs`).
    #[must_use]
    pub fn subs(&self) -> Vec<&Vec<Stmt>> {
        match self {
            Self::If { then_, els, .. } => vec![then_, els],
            Self::While { body, .. }
            | Self::UniversalLoop { body, .. }
            | Self::DoWhile { body, .. }
            | Self::For { body, .. }
            | Self::ForIn { body, .. }
            | Self::With { body, .. }
            | Self::As2ForIn { body, .. }
            | Self::As2IfFrameLoaded { body, .. }
            | Self::As2TellTarget { body, .. }
            | Self::Package { body, .. }
            | Self::Block(body) => vec![body],
            Self::Switch { cases, .. } => cases.iter().map(|case| &case.body).collect(),
            Self::Try {
                body,
                catches,
                finally,
            } => {
                let mut out: Vec<&Vec<Stmt>> = vec![body];
                out.extend(catches.iter().map(|catch| &catch.body));
                if let Some(finally) = finally {
                    out.push(finally);
                }
                out
            }
            Self::Goto { body, .. } => body.iter().collect(),
            _ => Vec::new(),
        }
    }

    /// Mutable direct sublists in print order.
    pub fn subs_mut(&mut self) -> Vec<&mut Vec<Stmt>> {
        match self {
            Self::If { then_, els, .. } => vec![then_, els],
            Self::While { body, .. }
            | Self::UniversalLoop { body, .. }
            | Self::DoWhile { body, .. }
            | Self::For { body, .. }
            | Self::ForIn { body, .. }
            | Self::With { body, .. }
            | Self::As2ForIn { body, .. }
            | Self::As2IfFrameLoaded { body, .. }
            | Self::As2TellTarget { body, .. }
            | Self::Package { body, .. }
            | Self::Block(body) => vec![body],
            Self::Switch { cases, .. } => cases.iter_mut().map(|case| &mut case.body).collect(),
            Self::Try {
                body,
                catches,
                finally,
            } => {
                let mut out: Vec<&mut Vec<Stmt>> = vec![body];
                out.extend(catches.iter_mut().map(|catch| &mut catch.body));
                if let Some(finally) = finally {
                    out.push(finally);
                }
                out
            }
            Self::Goto { body, .. } => body.iter_mut().collect(),
            _ => Vec::new(),
        }
    }

    /// Whether the statement prints empty (Java
    /// `GraphTargetItem.isEmpty` over converted forms).
    #[must_use]
    pub fn is_empty_stmt(&self) -> bool {
        match self {
            Self::Empty => true,
            Self::Decl(tokens) => tokens.is_empty(),
            Self::Text(text, _) | Self::ScriptEnd(text) | Self::CapturedDecl { text, .. } => {
                text.is_empty()
            }
            Self::Expr(expr) => matches!(expr.kind, ExprKind::Empty),
            _ => false,
        }
    }

    /// Expressions directly owned by this statement (all
    /// slots, print order).
    #[must_use]
    #[expect(
        clippy::match_same_arms,
        reason = "symmetric optional-child arms (exhaustive table)"
    )]
    pub fn direct_exprs(&self) -> Vec<ExprRef> {
        let mut out: Vec<ExprRef> = Vec::new();
        match self {
            Self::Expr(expr) => out.push(expr.clone()),
            Self::AssignLocal {
                value,
                compound_value,
                ..
            } => {
                if let Some(v) = value {
                    out.push(v.clone());
                }
                if let Some(v) = compound_value {
                    out.push(v.clone());
                }
            }
            Self::Assign { target, value, .. } => {
                out.push(target.clone());
                if let Some(v) = value {
                    out.push(v.clone());
                }
            }
            Self::TempDecl { value, .. } => out.push(value.clone()),
            Self::TempAssign { value, .. } => {
                if let Some(v) = value {
                    out.push(v.clone());
                }
            }
            Self::If { cond, .. } => out.push(cond.clone()),
            Self::While { cond, .. }
            | Self::UniversalLoop { cond, .. }
            | Self::DoWhile { cond, .. } => {
                out.extend(cond.iter().cloned());
            }
            Self::For {
                init, cond, step, ..
            } => {
                out.extend(init.iter().cloned());
                out.push(cond.clone());
                out.extend(step.iter().cloned());
            }
            Self::ForIn { expr, .. } => out.push(expr.clone()),
            Self::Switch {
                scrutinee, cases, ..
            } => {
                out.push(scrutinee.clone());
                for case in cases {
                    out.extend(case.values.iter().cloned());
                }
            }
            Self::With { target, .. } => out.push(target.clone()),
            Self::Return(value) => {
                if let Some(v) = value {
                    out.push(v.clone());
                }
            }
            Self::Throw(value) => out.push(value.clone()),
            Self::Push { value, .. } => {
                if let Some(v) = value {
                    out.push(v.clone());
                }
            }
            Self::Pop(value) => {
                if let Some(v) = value {
                    out.push(v.clone());
                }
            }
            Self::As2ForIn { variable, obj, .. } => {
                if let Some(v) = variable {
                    out.push(v.clone());
                }
                out.push(obj.clone());
            }
            Self::As2IfFrameLoaded { frame, .. } => out.push(frame.clone()),
            Self::As2TellTarget { target, .. } => out.push(target.clone()),
            Self::TraitSlotConst { value, .. } => {
                if let Some(v) = value {
                    out.push(v.clone());
                }
            }
            Self::Try { .. }
            | Self::Break { .. }
            | Self::Continue { .. }
            | Self::Label(_)
            | Self::Block(_)
            | Self::Empty
            | Self::Comment(_)
            | Self::Text(..)
            | Self::ScriptEnd(_)
            | Self::Goto { .. }
            | Self::CapturedDecl { .. }
            | Self::Package { .. }
            | Self::Decl(_) => {}
        }
        out
    }

    /// Expressions walked by Java `visitNoBlock` for this
    /// statement kind (AVM2 loop/if/switch/for headers and
    /// `with` scope only; AS2 clauses without an override
    /// walk their direct expressions and descend via
    /// `descends_no_block`).
    #[must_use]
    pub fn no_block_exprs(&self) -> Vec<ExprRef> {
        match self {
            Self::For { cond, .. } => vec![cond.clone()],
            Self::Block(_)
            | Self::Try { .. }
            | Self::Break { .. }
            | Self::Continue { .. }
            | Self::Label(_)
            | Self::Empty
            | Self::Comment(_)
            | Self::Text(..)
            | Self::ScriptEnd(_)
            | Self::Goto { .. }
            | Self::CapturedDecl { .. }
            | Self::Decl(_) => Vec::new(),
            _ => self.direct_exprs(),
        }
    }

    /// Whether Java `visitNoBlock` for this kind descends
    /// into sublists (default `visitNoBlock = visit` where
    /// no override exists: bare blocks and the AS2 clause
    /// items; AS2-shaped `try`/`with` bodies included).
    #[must_use]
    pub fn descends_no_block(&self, dialect: Dialect) -> bool {
        dialect == Dialect::As2 && matches!(self, Self::Try { .. } | Self::With { .. })
            || matches!(
                self,
                Self::Block(_)
                    | Self::UniversalLoop { .. }
                    | Self::As2ForIn { .. }
                    | Self::As2IfFrameLoaded { .. }
                    | Self::As2TellTarget { .. }
            )
    }
}

/// Collects temp indices read anywhere in a statement list
/// (Java `collectTempReads` over the top list).
#[must_use]
pub fn collect_temp_reads_list(stmts: &[Stmt]) -> HashSet<i32> {
    let mut read = HashSet::new();
    let mut visited = HashSet::new();
    for stmt in stmts {
        collect_temp_reads_stmt(stmt, &mut read, &mut visited);
    }
    read
}

fn collect_temp_reads_stmt(stmt: &Stmt, read: &mut HashSet<i32>, visited: &mut HashSet<usize>) {
    // AVM2 `getPrintedChildren`: a compound set-local walks
    // object + compound value only (the object is a bare
    // local register, no temp reads).
    if let Stmt::AssignLocal {
        compound_value: Some(compound),
        ..
    } = stmt
    {
        collect_temp_reads_expr(compound, read, visited);
        return;
    }
    match stmt {
        // Captured-text statements (declaration items and
        // opaque statement captures) lose their subtree at
        // conversion; temp references in the rendered text
        // count as reads (conservative superset of the
        // legacy `visitChildren` walk over those subtrees).
        Stmt::Text(text, _) => scan_temp_refs(text, read),
        Stmt::CapturedDecl { reads, .. } => {
            read.extend(reads.iter().copied());
        }
        // Declaration tokens lose their assigned-value
        // subtree at conversion (same captured-text rule).
        Stmt::Decl(tokens) => scan_temp_refs(&super::tokens::tokens_to_string(tokens), read),
        // `SetTemporaryItem` itself is not a read; its value
        // subtree is walked (a dup chain to the same index
        // still counts, as upstream).
        Stmt::TempDecl { value, .. } => collect_temp_reads_expr(value, read, visited),
        Stmt::TempAssign { value, .. } => {
            if let Some(v) = value {
                collect_temp_reads_expr(v, read, visited);
            }
        }
        _ => {
            for expr in stmt.direct_exprs() {
                collect_temp_reads_expr(&expr, read, visited);
            }
        }
    }
    for sub in stmt.subs() {
        for child in sub {
            collect_temp_reads_stmt(child, read, visited);
        }
    }
}

fn collect_temp_reads_expr(expr: &ExprRef, read: &mut HashSet<i32>, visited: &mut HashSet<usize>) {
    // Java `collectTempReads` identity-visited set: shared
    // dup-subtree `Rc`s walk once (else exponential).
    if !visited.insert(Rc::as_ptr(expr).cast::<()>() as usize) {
        return;
    }
    match &expr.kind {
        // Plain temp references count as reads;
        // set-temporary expressions do not (their own
        // index is a definition, as upstream), but their
        // value subtree is still walked below.
        ExprKind::Temp {
            index, set: false, ..
        } => {
            read.insert(*index);
        }
        // Opaque captures lose their subtree (see the
        // `Text` arm in `collect_temp_reads_stmt`).
        ExprKind::Opaque { rendered, .. } => scan_temp_refs(rendered, read),
        // `LocalRegAvm2Item` has no `visitChildren` override:
        // the default walks only the base value, never the
        // `computedValue` chain the IR `Local` carries.
        ExprKind::Local { .. } => return,
        ExprKind::AssignLocal {
            compound_value: Some(compound),
            ..
        } => {
            collect_temp_reads_expr(compound, read, visited);
            return;
        }
        ExprKind::As2Function { body, .. } => {
            for stmt in body {
                collect_temp_reads_stmt(stmt, read, visited);
            }
            return;
        }
        _ => {}
    }
    for child in super::query::children(expr) {
        collect_temp_reads_expr(&child, read, visited);
    }
}

/// Inserts every `_temp_<index>` reference found in
/// captured text into the read set (see the `Text` arm in
/// `collect_temp_reads_stmt`).
fn scan_temp_refs(text: &str, read: &mut HashSet<i32>) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i + 6 <= bytes.len() {
        if bytes[i..].starts_with(b"_temp_") {
            let mut j = i + 6;
            let negative = j < bytes.len() && bytes[j] == b'-';
            if negative {
                j += 1;
            }
            let start = j;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > start
                && let Ok(mut n) = text[start..j].parse::<i32>()
            {
                if negative {
                    n = -n;
                }
                read.insert(n);
            }
            i = j.max(i + 6);
        } else {
            i += 1;
        }
    }
}
