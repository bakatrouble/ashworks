// SPDX-License-Identifier: LGPL-3.0-or-later
//! `checkTry` split of `AVM2Graph` (part A:
//! catched-exception detection, after-part search,
//! try/finally command printing). Part B (catch
//! printing + assembly) lives in `check_try_catch`.
//! Java's aliased `AVM2LocalData` reference ports as
//! short `RefCell` borrows of the shared cell at
//! each phase (no borrow is held across nested
//! `printGraph` calls).

use ash_abc_core::structured::Exception;

use ffdec_graph::GraphContext;
use ffdec_graph::graph_part::GraphPartRef;
use ffdec_graph::ir::print_arena::StmtList;
use ffdec_graph::print::print_state::PrintCx;
use ffdec_graph::stop_part_kind::StopPartKind;
use ffdec_graph::translate_stack::TranslateStack;

use super::Avm2Graph;
use super::check_try_detect_walk::TryDetectWalk;

/// Detection-phase results handed to the catch/
/// assembly phase (Java `checkTry` locals).
pub(super) struct TryDetection {
    /// Catched exceptions excluding the finally (Java
    /// `catchedExceptions` after removal).
    pub(super) catched_exceptions: Vec<Exception>,
    /// Catched exception ids aligned with the above.
    pub(super) catched_ids: Vec<i32>,
    /// Finally exception, if any.
    pub(super) finally_exception: Option<Exception>,
    /// Finally index (-1 when none).
    pub(super) finally_index: i32,
    /// Switched register for the finally dispatch.
    pub(super) switched_reg: i32,
    /// Try commands (Java `tryCommands`).
    pub(super) try_commands: Vec<ffdec_graph::ir::Stmt>,
    /// Finally commands (Java `finallyCommands`).
    pub(super) finally_commands: Vec<ffdec_graph::ir::Stmt>,
    /// Finally target items (Java
    /// `finallyTargetItems`, inlined-finally body).
    pub(super) finally_target_items: Vec<ffdec_graph::ir::Stmt>,
    /// Inlined-finally flag.
    pub(super) inlined_finally: bool,
    /// Finally-as-unnamed-exception flag.
    pub(super) finally_as_unnamed: bool,
    /// Default part of the finally switch.
    pub(super) default_part: Option<GraphPartRef>,
    /// Finally body part.
    pub(super) finally_part: Option<GraphPartRef>,
    /// Part after the exception region (Java
    /// `exAfterPart`).
    pub(super) ex_after_part: Option<GraphPartRef>,
    /// Part after everything (Java `afterPart`).
    pub(super) after_part: Option<GraphPartRef>,
    /// Catch-after parts (Java `catchAfterParts`).
    pub(super) catch_after_parts: Vec<GraphPartRef>,
}

/// Arguments for [`check_try_detect`].
pub(super) struct CheckTryDetectInputs<'a, 'b> {
    pub graph: &'a mut GraphContext,
    pub cx: &'a mut PrintCx<'b>,
    pub current_ret: &'a StmtList,
    pub stack: &'a mut TranslateStack,
    pub part: &'a GraphPartRef,
    pub stop_part: &'a [GraphPartRef],
    pub stop_part_kind: &'a [StopPartKind],
    pub recursion_level: i32,
}

impl Avm2Graph {
    /// Java `checkPartOutput` → `checkTry` (part A:
    /// detection through finally printing; returns
    /// `None` when no try applies — Java `false`).
    #[must_use]
    pub(super) fn check_try_detect(&self, args: CheckTryDetectInputs) -> Option<TryDetection> {
        TryDetectWalk::run(self, args)
    }
}
