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
            | Self::As3Package { body, .. }
            | Self::As3Class { members: body, .. }
            | Self::As3Interface { members: body, .. }
            | Self::Block(body) => vec![body],
            Self::As3InlineBody(method_body)
            | Self::As3Method {
                body: Some(method_body),
                ..
            } => vec![&method_body.body.stmts],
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
            | Self::As3Package { body, .. }
            | Self::As3Class { members: body, .. }
            | Self::As3Interface { members: body, .. }
            | Self::Block(body) => vec![body],
            Self::As3InlineBody(method_body)
            | Self::As3Method {
                body: Some(method_body),
                ..
            } => vec![&mut method_body.body.stmts],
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
    #[expect(
        clippy::too_many_lines,
        reason = "exhaustive per-variant table (one arm per Stmt kind)"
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
            Self::Pop(value, _) => {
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
            | Self::As3Import(_)
            | Self::As3UseNamespace(_)
            | Self::As3UsePragma(_)
            | Self::As3Include(_)
            | Self::As3Package { .. }
            | Self::As3Class { .. }
            | Self::As3Interface { .. }
            | Self::As3Method { .. }
            | Self::As3InlineBody(_) => {}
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
            | Self::CapturedDecl { .. } => Vec::new(),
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
