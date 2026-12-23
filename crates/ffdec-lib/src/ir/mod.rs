// SPDX-License-Identifier: LGPL-3.0-or-later
//! Closed `Rc`-shared `Expr`/`Stmt` IR (design
//! /§3).
//!
//! Evaluation, simplification, naming and printing are
//! separate passes over this tree (`eval`, `simplify`,
//! `names`, `tokens`, `shape`); no trait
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
//! nul-writer print pass (risk 1 audit: writer
//! mutation sites in old `appendTo` bodies — generated
//! namespaces in `GetLex`/`NameSpace`, `label_used` cells on
//! loops, `label_required` cells on break/continue,
//! `findproperty` writer-length probes — are all resolved
//! at conversion time, never at print time).

use std::rc::Rc;

pub mod coerce;
pub mod cond_tails;
pub(crate) mod cond_tails_check;
pub(crate) mod cond_tails_nested;
pub(crate) mod cond_tails_one;
pub mod convert;
pub mod counters;
pub mod eval;
pub mod eval_binary;
pub mod eval_ctx;
pub mod eval_time;
pub mod expr;
pub mod expr_types;
pub mod final_passes;
pub mod final_process;
pub(crate) mod final_process_after;
pub(crate) mod final_process_as2;
pub(crate) mod final_process_as2_chains;
pub(crate) mod final_process_as2_deep;
pub(crate) mod final_process_as2_forin;
pub(crate) mod final_process_as2_forin_key;
pub(crate) mod final_process_as2_forin_set;
pub(crate) mod final_process_as2_frame;
pub(crate) mod final_process_as2_tell;
pub mod final_process_avm2;
pub(crate) mod final_process_avm2_bottom;
pub mod final_process_avm2_cleanup;
pub mod final_process_avm2_comma;
pub(crate) mod final_process_avm2_enum;
pub(crate) mod final_process_avm2_enum_direct;
pub(crate) mod final_process_avm2_equal;
pub(crate) mod final_process_avm2_equal_groups;
pub(crate) mod final_process_avm2_filter;
pub(crate) mod final_process_avm2_find;
pub mod final_process_avm2_invert;
pub(crate) mod final_process_avm2_switch;
pub(crate) mod final_process_avm2_switch_fold;
pub(crate) mod final_process_breaks;
pub mod final_process_cleanup_parts;
pub mod goto_expand;
pub mod goto_ifs;
pub mod goto_ifs2;
pub mod lower;
pub mod lower_as2;
pub mod merge_conditionals;
pub mod names;
pub mod node;
pub mod ops;
pub mod print_arena;
pub mod process_ifs;
pub mod process_switches;
pub mod propagate_breaks;
pub mod propagate_loops;
pub mod query;
pub mod query_call;
pub mod query_type;
pub mod resolve_pops;
pub(crate) mod resolve_pops_assign;
pub(crate) mod resolve_pops_phases;
pub(crate) mod resolve_pops_tree;
pub mod shape;
pub mod simplify;
pub mod stack_finish;
pub mod stmt;
pub mod temp_reads;
pub mod temp_walk;
pub mod traverse;

pub mod as3_decl;

pub use as3_decl::{As3Metadata, As3MethodKind, As3Param, ConvertedAs3Method};
pub use expr::{As2ClassMember, As2ClassMemberKind, ExprKind, Lit, ObjectPair, TypeExpr};
pub use ops::{BinOp, UnOp};
pub use stmt::Stmt;

/// One catch clause.
#[derive(Debug, Clone, PartialEq)]
pub struct Catch {
    /// Variable name text.
    pub var: String,
    /// Type name text.
    pub ty: String,
    /// Catch body.
    pub body: Vec<Stmt>,
}

/// One switch case (values sharing one body).
#[derive(Debug, Clone, PartialEq)]
pub struct SwitchCase {
    /// Case values (each prints its own label line).
    pub values: Vec<ExprRef>,
    /// Case body.
    pub body: Vec<Stmt>,
}

/// Shared expression node (Java item reference).
pub type ExprRef = Rc<Expr>;

/// Expression node.
#[derive(Debug, Clone, PartialEq)]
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
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    /// Statements.
    pub stmts: Vec<Stmt>,
    /// Source dialect.
    pub dialect: Dialect,
    /// Temp indices marked as declarations by the final
    /// handle pass (merged into the print context by the
    /// token printers).
    pub temp_declarations: std::collections::HashSet<i32>,
}

impl Body {
    /// Empty AS3 body.
    #[must_use]
    pub fn default_as3() -> Self {
        Self {
            stmts: Vec::new(),
            dialect: Dialect::As3,
            temp_declarations: std::collections::HashSet::new(),
        }
    }
}
