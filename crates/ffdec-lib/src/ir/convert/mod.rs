// SPDX-License-Identifier: LGPL-3.0-or-later
//! Throwaway old-item -> IR converter (FLEX-275 S2; deleted
//! at S4 per the design). Dual-render tests prove the new
//! printer/evaluator against the old `appendTo`/`getResult`
//! on real bodies before any producer changes (S3).
//!
//! Name rendering happens here (the naming pass for the
//! converter): display texts are captured from the old
//! printers once, with generated-namespace registrations
//! carried across renders in body order, so the IR printer
//! stays side-effect free.

use std::collections::HashMap;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::model::unbounded_type_item::UnboundedTypeItem;

use super::eval::{self, EvalCtx};
use super::expr::TypeExpr;
use super::{Body, Dialect, Expr, ExprKind, ExprRef, Stmt};

mod capture;
mod decl_item;
pub use capture::{check_eval, convert_ty, convert_ty_opt, expr_label, has_children, opaque};
pub mod expr;
pub mod expr2;
pub mod expr3;
pub mod expr_as2;
pub mod expr_as2_clauses;
pub mod expr_as2_items;
pub mod expr_call;
pub mod expr_core;
pub mod expr_exotic;
pub mod expr_unary;
pub mod member;
pub mod size;
pub mod stmt;
pub mod stmt_if;

/// Conversion accounting (opaque counts are reported, never
/// silent — FLEX-275 risk 4).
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
    pub expr_addrs: std::collections::HashMap<usize, i32>,
    /// Source instruction positions by converted-expr
    /// `Rc` pointer for AS2 store-register/direct-value
    /// items (copied-enumeration-key read matching;
    /// Java `getPos()`).
    pub expr_positions: std::collections::HashMap<usize, i32>,
}

/// Shared Rc-conversion memo (Weak retention both
/// sides; see `ConvertCtx::memo`).
pub type ConversionMemo = HashMap<usize, (std::rc::Weak<dyn GraphTargetItem>, std::rc::Weak<Expr>)>;

/// Conversion context.
pub struct ConvertCtx<'a> {
    /// Outer local data (naming input).
    pub ld: &'a LocalData,
    /// Body dialect.
    pub dialect: Dialect,
    /// Scoped local-data override (AS2 class/with/function/try
    /// scopes clone `LocalData` like the old printers).
    pub ld_override: Option<LocalData>,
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
    /// New context over `ld`.
    #[must_use]
    pub fn new(ld: &'a LocalData, dialect: Dialect) -> Self {
        Self {
            ld,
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

    /// Effective local data (scoped clone when active).
    #[must_use]
    pub fn ld(&self) -> &LocalData {
        self.ld_override.as_ref().unwrap_or(self.ld)
    }

    /// Installs a scoped local-data clone, returning the previous
    /// override for restoration.
    pub fn set_scoped_ld(&mut self, ld: LocalData) -> Option<LocalData> {
        self.ld_override.replace(ld)
    }

    /// Restores a previous scoped local-data override.
    pub fn restore_ld(&mut self, previous: Option<LocalData>) {
        self.ld_override = previous;
    }

    /// Renders an old item once (naming capture), carrying
    /// generated-namespace registrations forward.
    pub fn render_text(&mut self, item: &dyn GraphTargetItem) -> String {
        let mut writer = GraphTextWriter::new();
        writer.set_generated_namespaces(self.gen_ns.clone());
        let ld = self.ld_override.as_ref().unwrap_or(self.ld);
        item.append_to(&mut writer, ld);
        self.gen_ns.clone_from(writer.generated_namespaces());
        writer.as_str().to_string()
    }

    /// Renders with the full `toString` funnel (offset
    /// frame; used where old code called `to_string_with`).
    pub fn render_try_text(&mut self, item: &dyn GraphTargetItem) -> String {
        let mut writer = GraphTextWriter::new();
        writer.set_generated_namespaces(self.gen_ns.clone());
        let ld = self.ld_override.as_ref().unwrap_or(self.ld);
        item.to_string_with(&mut writer, ld, "", false);
        self.gen_ns.clone_from(writer.generated_namespaces());
        writer.as_str().to_string()
    }
}

/// Finishes an AS1/2 action tree to a token-printable
/// `Body` (step-7 flip: the tree is already IR from
/// `printGraph`; the boundary passes run in legacy
/// order over the captured final data).
#[must_use]
pub fn convert_actions_body(
    mut stmts: Vec<Stmt>,
    local_data: &LocalData,
    captured_final_data: Option<&crate::flash::final_process_local_data::FinalProcessLocalData>,
    version: i32,
) -> Body {
    let mut ctx = ConvertCtx::new(local_data, Dialect::As2);
    ctx.budget = Some(BODY_CONVERSION_BUDGET);
    ctx.computed_limit = Some(size::COMPUTED_LIMIT);
    crate::ir::stack_finish::finish_boundary_ref(&mut ctx, &mut stmts, captured_final_data);
    let mut conversion_expr_addrs = std::mem::take(&mut ctx.report.expr_addrs);
    let mut conversion_expr_positions = std::mem::take(&mut ctx.report.expr_positions);
    if let Some(data) = captured_final_data {
        conversion_expr_addrs.extend(data.conversion_expr_addrs.iter().map(|(k, v)| (*k, *v)));
        conversion_expr_positions
            .extend(data.conversion_expr_positions.iter().map(|(k, v)| (*k, *v)));
    }
    drop(ctx);
    // Promote unpopped pushes, then `finalProcessAll` on the IR.
    if let Some(data) = captured_final_data {
        crate::ir::resolve_pops::promote_unpopped_pushes(&mut stmts, data.as2_shared_operand_stack);
        crate::ir::final_process_as2::run_boundary(
            &mut stmts,
            data,
            version,
            &conversion_expr_addrs,
            &conversion_expr_positions,
        );
    }
    // Tail passes run on the IR tree here (legacy order).
    let root_snapshot = stmts.clone();
    crate::ir::cond_tails::structure_shared_conditional_tails(
        &mut stmts,
        &root_snapshot,
        Dialect::As2,
    );
    drop(root_snapshot);
    crate::ir::final_passes::remove_unreachable_commands(&mut stmts, Dialect::As2);
    crate::ir::final_passes::remove_unread_set_temporaries(&mut stmts);
    let temp_declarations =
        crate::ir::final_passes::handle_set_temporary_declarations(&mut stmts, Dialect::As2);
    Body {
        stmts,
        dialect: Dialect::As2,
        temp_declarations,
    }
}

/// Converts a top-level item list into a body.
#[must_use]
pub fn convert_body(
    items: &[Box<dyn GraphTargetItem>],
    ld: &LocalData,
    dialect: Dialect,
) -> (Body, ConvertReport) {
    let mut ctx = ConvertCtx::new(ld, dialect);
    let stmts = stmt::convert_list(&mut ctx, items);
    (
        Body {
            stmts,
            dialect,
            temp_declarations: std::collections::HashSet::new(),
        },
        ctx.report,
    )
}

/// Converts with an explicit context (tests enable eval
/// cross-checks).
#[must_use]
pub fn convert_body_ctx(
    ctx: &mut ConvertCtx<'_>,
    items: &[Box<dyn GraphTargetItem>],
) -> Vec<super::Stmt> {
    stmt::convert_list(ctx, items)
}

/// Recorded IR of a Dup-family item (`DuplicateItem` or
/// `DuplicateSourceItem`), when the stack recorded one.
fn recorded_dup_ir(item: &dyn GraphTargetItem) -> Option<(i32, ExprRef)> {
    use crate::graph::model::duplicate_item::DuplicateItem;
    use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
    let any = item.as_any();
    let temp_index = if let Some(dup) = any.downcast_ref::<DuplicateItem>() {
        dup.temp_index
    } else {
        any.downcast_ref::<DuplicateSourceItem>()?.temp_index
    };
    item.base().recorded_ir.clone().map(|ir| (temp_index, ir))
}

/// Converts an old item to an expression, dispatching over
/// the family modules; unknown nodes fall back to counted
/// opaque captures.
pub fn convert_expr(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> ExprRef {
    let converted = convert_expr_inner(ctx, item);
    expr_exotic::record_src_addr(ctx, item, &converted);
    converted
}

fn convert_expr_inner(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> ExprRef {
    super::counters::add_conversion();
    // Dup chains: the stack recorded the dup target IR when
    // the DuplicateItem/DuplicateSourceItem was created; share
    // that node instead of re-walking the old subtree per
    // reference (the old walk exhausted the budget on idx17866).
    if let Some((temp_index, ir)) = recorded_dup_ir(item) {
        ctx.report.dup_reads.push((temp_index, ir.clone()));
        return ir;
    }
    // Step-7 flip: IR-only stack values (and other
    // recorded items) convert to their recorded IR in
    // production stack contexts (memo present); the
    // whole-body boundary conversion (memo absent)
    // keeps re-deriving from the item tree.
    if ctx.memo.is_some()
        && let Some(ir) = item.base().recorded_ir.clone()
    {
        return ir;
    }
    if let Some(budget) = &mut ctx.budget {
        if *budget == 0 {
            super::counters::add_budget_trip();
            ctx.report.fallback_renders += 1;
            *ctx.report
                .opaque_childless
                .entry("BudgetExceeded".to_string())
                .or_default() += 1;
            return Expr::at(
                ExprKind::Opaque {
                    name: Rc::from("BudgetExceeded"),
                    rendered: Rc::from(""),
                    prec: item.get_precedence(),
                },
                item.get_line(),
            );
        }
        *budget -= 1;
    }
    if let Some((label, converted)) = expr::convert_family(ctx, item) {
        ctx.report.converted_exprs += 1;
        check_eval(ctx, item, label, &converted);
        return converted;
    }
    if let Some((label, converted)) = expr2::convert_family(ctx, item) {
        ctx.report.converted_exprs += 1;
        check_eval(ctx, item, label, &converted);
        return converted;
    }
    if let Some((label, converted)) = expr3::convert_family(ctx, item) {
        ctx.report.converted_exprs += 1;
        check_eval(ctx, item, label, &converted);
        return converted;
    }
    if let Some((label, converted)) = expr_as2::convert_family(ctx, item) {
        ctx.report.converted_exprs += 1;
        check_eval(ctx, item, label, &converted);
        return converted;
    }
    let label = expr_label(item);
    let converted = opaque(ctx, item, &label);
    check_eval(ctx, item, &label, &converted);
    converted
}

/// Memo entry cap for Rc-sourced conversions on one
/// stack (distinct computed values per body are far
/// below this; the cap bounds retention on huge bodies).
pub const MEMO_CAP: usize = 4096;

/// Converts an Rc-sourced item with memoization: shared
/// computed-value DAGs convert once and Rc-share in IR
/// (tree-unfolding them per reference is the idx372
/// blowup this exists to prevent).
pub fn convert_memoized(ctx: &mut ConvertCtx<'_>, item: &Rc<dyn GraphTargetItem>) -> ExprRef {
    let key = std::ptr::from_ref(item.as_ref()).cast::<()>() as usize;
    if let Some(memo) = ctx.memo.as_deref()
        && let Some((_, weak_ir)) = memo.get(&key)
        && let Some(hit) = weak_ir.upgrade()
    {
        return hit;
    }
    let converted = convert_expr(ctx, item.as_ref());
    if let Some(memo) = ctx.memo.as_deref_mut() {
        if memo.len() >= MEMO_CAP {
            memo.clear();
        }
        memo.insert(key, (Rc::downgrade(item), Rc::downgrade(&converted)));
    }
    converted
}
