// SPDX-License-Identifier: LGPL-3.0-or-later
//! Closed `Rc`-shared `Expr`/`Stmt` IR (FLEX-275 S1, design
//! `docs/workflow/ffdec-ir-redesign.md` §2A/§3).
//!
//! Evaluation, simplification, naming and printing are
//! separate passes over this tree (`eval`, `simplify`,
//! `names`, `print_expr`/`print_stmt`, `shape`); no trait
//! object appears anywhere in the new tree and `Rc::ptr_eq`
//! is Java `==`. The old `GraphTargetItem` producer is
//! untouched in S1/S2: `convert` builds this IR from today's
//! item structs and dual-render tests prove the new printer
//! and evaluator against the old `appendTo`/`getResult`.
//!
//! Display texts that depend on the constant pool (member /
//! lex names, `this` forms, declaration headers) are
//! resolved once by the naming/conversion pass and stored
//! as strings, so printing is side-effect free: the naming
//! pass owns used-name sets and loop labels are pre-assigned
//! (`While::label` etc.) instead of `Cell` mutation during a
//! nul-writer print pass (FLEX-275 risk 1 audit: writer
//! mutation sites in old `appendTo` bodies — generated
//! namespaces in `GetLex`/`NameSpace`, `label_used` cells on
//! loops, `label_required` cells on break/continue,
//! `findproperty` writer-length probes — are all resolved
//! at conversion time, never at print time).

use std::rc::Rc;

pub mod convert;
pub mod counters;
pub mod eval;
pub mod eval_ctx;
pub mod eval_time;
pub mod expr;
pub mod names;
pub mod node;
pub mod ops;
pub mod print_expr;
pub mod print_expr_call;
pub mod print_expr_ops;
pub mod print_stmt;
pub mod print_stmt2;
pub mod query;
pub mod query_type;
pub mod shape;
pub mod simplify;
pub mod stmt;
pub mod tokens;

pub use expr::{ExprKind, Lit, ObjectPair, TypeExpr};
pub use ops::{BinOp, UnOp};
pub use stmt::{Catch, Stmt, SwitchCase};

/// Shared expression node (Java item reference).
pub type ExprRef = Rc<Expr>;

/// Expression node.
#[derive(Debug)]
pub struct Expr {
    /// Node kind.
    pub kind: ExprKind,
    /// Source line (Java `getLine()`), 0 when unknown.
    pub line: i32,
}

impl Expr {
    /// Wraps a kind with no source line.
    #[must_use]
    pub fn new(kind: ExprKind) -> ExprRef {
        Rc::new(Self { kind, line: 0 })
    }

    /// Wraps a kind with a source line.
    #[must_use]
    pub fn at(kind: ExprKind, line: i32) -> ExprRef {
        Rc::new(Self { kind, line })
    }
}

/// Source dialect of a body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    /// AS3 (AVM2).
    As3,
    /// AS2 (ActionScript 2).
    As2,
}

/// One converted method body.
#[derive(Debug)]
pub struct Body {
    /// Statements.
    pub stmts: Vec<Stmt>,
    /// Source dialect.
    pub dialect: Dialect,
}
