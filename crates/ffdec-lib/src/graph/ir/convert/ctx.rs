// SPDX-License-Identifier: LGPL-3.0-or-later
//! Conversion context and accounting for the old-item ->
//! IR converter (split of `convert/mod.rs` for the layout
//! limit); re-exported at `convert` so paths are unchanged.

use std::collections::HashMap;
use std::rc::Rc;

use crate::graph::dotted_chain::DottedChain;
use crate::graph::ir::eval::EvalCtx;
use crate::graph::ir::{Dialect, Expr, ExprRef};
use crate::graph::item_arena::{ItemBox, ItemId, with_item};
use crate::graph::model::local_data::{LocalDataParts, RenderState, SharedContext};

/// Conversion accounting (opaque counts are reported, never
/// silent —  risk 4).
#[derive(Debug, Default)]
pub struct ConvertReport {
    /// Expressions converted structurally.
    pub converted_exprs: usize,
    /// Statements converted structurally.
    pub converted_stmts: usize,
    /// Childless pure-text opaque captures by Java type.
    pub opaque_childless: HashMap<String, usize>,
    /// Not-yet-modelled nodes with children (rendered-text
    /// fallback) by Java type.
    pub opaque_with_children: HashMap<String, usize>,
    /// Name/display texts captured from old printers
    /// (member-empty-base, getlex, slot, this, namexpr).
    pub name_captured: usize,
    /// Eval cross-checks performed (old vs new per node).
    pub eval_checks: usize,
    /// Eval mismatches found.
    pub eval_mismatches: usize,
    /// First mismatch descriptions (capped).
    pub eval_mismatch_examples: Vec<String>,
    /// Print-render mismatches are measured by tests, not
    /// here; this counter tracks fallback renders.
    pub fallback_renders: usize,
    /// Dup reads served from the recorded stack IR:
    /// `(temp_index, shared expr)` per hit (temp-read
    /// accounting for the post-inject unread sweep).
    pub dup_reads: Vec<(i32, ExprRef)>,
    /// Source instruction addresses by converted-expr `Rc`
    /// pointer for local-reg/set-local/has-next items
    /// (final-process register-usage keys; Java
    /// `src.getAddress()`).
    pub expr_addrs: HashMap<usize, i32>,
    /// Source instruction positions by converted-expr
    /// `Rc` pointer for AS2 store-register/direct-value
    /// items (copied-enumeration-key read matching;
    /// Java `getPos()`).
    pub expr_positions: HashMap<usize, i32>,
}

/// Shared Rc-conversion memo (Weak retention both
/// sides; see `ConvertCtx::memo`).
pub type ConversionMemo = HashMap<usize, (std::rc::Weak<ItemBox>, std::rc::Weak<Expr>)>;

/// Conversion context.
pub struct ConvertCtx<'a> {
    /// Outer shared print context (naming input).
    pub shared: &'a SharedContext,
    /// Outer render state (naming input).
    pub state: &'a RenderState,
    /// Body dialect.
    pub dialect: Dialect,
    /// Scoped local-data override (AS2 class/with/function/try
    /// scopes clone the parts like the old printers).
    pub ld_override: Option<LocalDataParts>,
    /// Generated-namespace registrations carried in order.
    pub gen_ns: HashMap<String, DottedChain>,
    /// Eval memo.
    pub eval: EvalCtx,
    /// Report accumulator.
    pub report: ConvertReport,
    /// Whether eval cross-checks run (dual tests enable).
    pub check_eval: bool,
    /// Shared conversion memo for Rc-sourced items
    /// (stack-carried in production; `None` in tests).
    /// Weak retention keyed by `Rc` data pointer (a hit
    /// requires the same allocation still alive, and
    /// dead entries pin nothing); bounded by
    /// clear-on-cap in `convert_memoized`.
    pub memo: Option<&'a mut ConversionMemo>,
    /// Production unfolded-size cap for converted
    /// `computed_value` trees (`None` = unlimited, the
    /// dual-test setting; see `size::COMPUTED_LIMIT`).
    pub computed_limit: Option<usize>,
    /// Production per-conversion node budget (`None` =
    /// unlimited, the dual-test setting). Each
    /// `convert_expr` entry spends one node; at zero
    /// the subtree converts to a cheap counted opaque
    /// (no render, no recursion). Bounds transitional
    /// dual-carry conversion of huge operand trees
    /// arriving unrecorded via splice/output paths
    /// (idx372 measured O(n^2) reconversion at ~175M
    /// conversions vs <1M bounded); recorded IR
    /// (output flip) makes this path cold.
    pub budget: Option<usize>,
}

/// Production per-conversion node budget (see
/// `ConvertCtx::budget`).
pub const PROD_CONVERSION_BUDGET: usize = 2048;

/// Body-level safety cap for converting a whole structured
/// method body to IR for production printing. Counted and
/// reported; generous so normal bodies never trip it, while
/// pathological DAGs still fail loudly.
pub const BODY_CONVERSION_BUDGET: usize = 2_000_000;

impl<'a> ConvertCtx<'a> {
    /// New context over the shared context and render state.
    #[must_use]
    pub fn new(shared: &'a SharedContext, state: &'a RenderState, dialect: Dialect) -> Self {
        Self {
            shared,
            state,
            dialect,
            ld_override: None,
            gen_ns: HashMap::new(),
            eval: EvalCtx::new(),
            report: ConvertReport::default(),
            check_eval: false,
            memo: None,
            computed_limit: None,
            budget: None,
        }
    }

    /// Effective shared context (scoped clone when active).
    #[must_use]
    pub fn shared(&self) -> &SharedContext {
        self.ld_override
            .as_ref()
            .map_or(self.shared, |parts| &parts.shared)
    }

    /// Effective render state (scoped clone when active).
    #[must_use]
    pub fn state(&self) -> &RenderState {
        self.ld_override
            .as_ref()
            .map_or(self.state, |parts| &parts.state)
    }

    /// Installs a scoped local-data clone, returning the previous
    /// override for restoration.
    pub fn set_scoped_ld(&mut self, ld: LocalDataParts) -> Option<LocalDataParts> {
        self.ld_override.replace(ld)
    }

    /// Restores a previous scoped local-data override.
    pub fn restore_ld(&mut self, previous: Option<LocalDataParts>) {
        self.ld_override = previous;
    }

    /// Renders an old item once (naming capture), carrying
    /// generated-namespace registrations forward.
    pub fn render_item(&mut self, item_id: ItemId) -> String {
        let mut ld = LocalDataParts {
            shared: self.shared().clone(),
            state: self.state().clone(),
        };
        ld.shared.generated_namespaces = Some(Rc::new(self.gen_ns.clone()));
        with_item(item_id, |item| {
            item.tokens(&ld.shared, &ld.state).render_as3()
        })
        .unwrap_or_default()
    }
}
