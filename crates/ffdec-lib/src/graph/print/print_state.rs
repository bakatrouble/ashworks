// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared context/state of `printGraph` (split of
//! `Graph.java`): `PrintCx` (Java parameters) and
//! `PrintState` (Java loop locals threaded through branch
//! helpers).

use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::base_local_data::BaseLocalData;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::ir::print_arena::{StmtList, empty_stmt_list};
use crate::graph::ir::{Dialect, ExprKind, ExprRef, Stmt};
use crate::graph::loop_::LoopRef;
use crate::graph::model::local_data::LocalDataParts;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;
use crate::helpers::reference::Reference;

/// Shared print-graph context (Java `printGraph`
/// parameters), split by concern: mutable output
/// sinks vs. shared inputs.
pub struct PrintCx<'a> {
    /// Mutable output sinks written during print.
    pub output: PrintOutput<'a>,
    /// Shared inputs read during print.
    pub inputs: PrintInputs<'a>,
}

/// Mutable output sinks of a print (Java
/// `printGraph` result collections).
pub struct PrintOutput<'a> {
    /// Found goto labels in discovery order (Java
    /// `foundGotos` records; step 7 flip).
    pub found_gotos: &'a mut Vec<Option<String>>,
    /// Part codes (Java `partCodes`).
    pub part_codes: &'a mut Vec<(GraphPartRef, StmtList)>,
    /// Part code positions (Java `partCodePos`).
    pub part_code_pos: &'a mut Vec<(GraphPartRef, i32)>,
    /// Visited parts (Java `visited`).
    pub visited: &'a mut Vec<GraphPartRef>,
    /// Loops (Java `loops`).
    pub loops: &'a mut Vec<LoopRef>,
}

/// Shared inputs of a print (Java `printGraph`
/// parameters that printing reads).
pub struct PrintInputs<'a> {
    /// Has-empty-stack-pops flag (Java `hasEmptyStackPops`).
    pub has_empty_stack_pops: &'a Reference<bool>,
    /// Local data cell (Java `localData`).
    pub local_data: &'a Rc<RefCell<dyn BaseLocalData>>,
    /// All parts (Java `allParts`).
    pub all_parts: &'a [GraphPartRef],
    /// Throw states (Java `throwStates`).
    pub throw_states: &'a mut [ThrowState],
    /// Static operation (unused, Java `staticOperation`).
    pub static_operation: i32,
    /// Debug path (Java `path`).
    pub path: Option<&'a str>,
}

impl PrintInputs<'_> {
    /// IR conversion local data for on-demand
    /// item→IR conversion during print (step-7 flip).
    #[must_use]
    pub fn ir_ld(&self) -> LocalDataParts {
        self.local_data.borrow().ir_local_data()
    }

    /// IR dialect of this print.
    #[must_use]
    pub fn dialect(&self) -> Dialect {
        dialect_of(&*self.local_data.borrow())
    }
}

/// IR dialect for a local-data instance (AVM2 local
/// data → AS3, otherwise AS2).
#[must_use]
pub fn dialect_of(local_data: &dyn BaseLocalData) -> Dialect {
    if local_data
        .as_any()
        .downcast_ref::<Avm2LocalData>()
        .is_some()
    {
        Dialect::As3
    } else {
        Dialect::As2
    }
}

/// Mutable per-walk loop state (Java `printGraph` locals).
#[derive(Default)]
pub struct PrintState {
    /// Whether the current part starts a loop (Java `isLoop`).
    pub is_loop: bool,
    /// Current loop (Java `currentLoop`).
    pub current_loop: Option<LoopRef>,
    /// Universal loop statement being built (Java
    /// `loopItem`).
    pub loop_item: Option<Stmt>,
    /// Current loop statement (Java `li`).
    pub li: Option<Stmt>,
    /// Loop type decided (Java `loopTypeFound`).
    pub loop_type_found: bool,
    /// Do-while candidate (Java `doWhileCandidate`).
    pub do_while_candidate: bool,
    /// Precontinue commands (Java `precontinueCommands`).
    pub precontinue_commands: StmtList,
    /// Stack before the loop (Java `sPreLoop`).
    pub s_pre_loop: Option<TranslateStack>,
    /// Next part to continue at (Java `nextOnePart`).
    pub next_one_part: Option<GraphPartRef>,
}

impl PrintState {
    pub(crate) fn new() -> Self {
        Self {
            precontinue_commands: empty_stmt_list(),
            ..Self::default()
        }
    }

    pub(crate) fn reset_print_part_state(&mut self) {
        self.is_loop = false;
        self.li = None;
        self.current_loop = None;
        self.loop_type_found = false;
        self.do_while_candidate = false;
        self.precontinue_commands = empty_stmt_list();
        self.s_pre_loop = None;
    }
}

/// Java `Helper.formatAddress` default (hex, `%04x`;
/// `decimalAddress` config defaults false and no
/// `Configuration` port exists yet — documented assumption).
#[must_use]
pub fn format_address(address: i64) -> String {
    format!("{address:04x}")
}

/// Exit-item predicate over IR statements (mirrors
/// `ir::resolve_pops::is_exit_stmt`).
pub(crate) fn is_exit_stmt(stmt: &Stmt) -> bool {
    use crate::graph::ir::ExprKind;

    matches!(stmt, Stmt::ScriptEnd(_) | Stmt::Return(_) | Stmt::Throw(_))
        || matches!(stmt, Stmt::Text(text, _) if text.starts_with("§§invalid("))
        || matches!(
            stmt,
            Stmt::Expr(e) if matches!(&e.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "InvalidAvm2Item")
        )
}

/// Whether a statement is a block (Java `Block` family;
/// mirrors `NodeKind::is_block` plus AS2 clauses).
pub(crate) fn is_block_stmt(stmt: &Stmt) -> bool {
    matches!(
        stmt,
        Stmt::If { .. }
            | Stmt::While { .. }
            | Stmt::DoWhile { .. }
            | Stmt::For { .. }
            | Stmt::Switch { .. }
            | Stmt::Goto { .. }
            | Stmt::UniversalLoop { .. }
            | Stmt::ForIn { .. }
            | Stmt::Try { .. }
            | Stmt::With { .. }
            | Stmt::Block(_)
            | Stmt::As2ForIn { .. }
            | Stmt::As2IfFrameLoaded { .. }
            | Stmt::As2TellTarget { .. }
            | Stmt::Package { .. }
    )
}

/// Through-duplicate unwrap over IR (Java
/// `getThroughDuplicate`: duplicate reads resolve to
/// their source value).
pub(crate) fn through_duplicate(expr: &ExprRef) -> ExprRef {
    match &expr.kind {
        ExprKind::Temp {
            dup: true,
            value: Some(value),
            ..
        }
        | ExprKind::Temp {
            dup_src: true,
            value: Some(value),
            ..
        } => through_duplicate(value),
        _ => expr.clone(),
    }
}

/// Temp index carried by an expression (Java
/// `tempIndexOf` over duplicate/temporary items).
pub(crate) fn temp_index_of_expr(expr: &ExprRef) -> Option<i32> {
    match &expr.kind {
        ExprKind::Temp { index, .. } => Some(*index),
        _ => None,
    }
}
