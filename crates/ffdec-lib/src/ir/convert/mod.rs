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
use crate::graph::model::unbounded_type_item::UnboundedTypeItem;

use super::eval::{self, EvalCtx};
use super::expr::TypeExpr;
use super::{Body, Dialect, Expr, ExprKind, ExprRef};

mod decl_item;
pub mod expr;
pub mod expr2;
pub mod expr3;
pub mod expr_as2;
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
            gen_ns: HashMap::new(),
            eval: EvalCtx::new(),
            report: ConvertReport::default(),
            check_eval: false,
            memo: None,
            computed_limit: None,
            budget: None,
        }
    }

    /// Renders an old item once (naming capture), carrying
    /// generated-namespace registrations forward.
    pub fn render_text(&mut self, item: &dyn GraphTargetItem) -> String {
        let mut writer = GraphTextWriter::new();
        writer.set_generated_namespaces(self.gen_ns.clone());
        item.append_to(&mut writer, self.ld);
        self.gen_ns.clone_from(writer.generated_namespaces());
        writer.as_str().to_string()
    }

    /// Renders with the full `toString` funnel (offset
    /// frame; used where old code called `to_string_with`).
    pub fn render_try_text(&mut self, item: &dyn GraphTargetItem) -> String {
        let mut writer = GraphTextWriter::new();
        writer.set_generated_namespaces(self.gen_ns.clone());
        item.to_string_with(&mut writer, self.ld, "", false);
        self.gen_ns.clone_from(writer.generated_namespaces());
        writer.as_str().to_string()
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
    (Body { stmts, dialect }, ctx.report)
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

/// Whether the old item has visited children (opaque
/// legality: childless pure-text only).
pub fn has_children(item: &dyn GraphTargetItem) -> bool {
    struct Count(usize);
    impl crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface for Count {
        fn visit(&mut self, _item: &dyn GraphTargetItem) -> bool {
            self.0 += 1;
            true
        }
    }
    let mut counter = Count(0);
    item.visit_children(&mut counter);
    counter.0 > 0
}

/// Opaque fallback capture (counted in the report).
pub fn opaque(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem, label: &str) -> ExprRef {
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
    Expr::at(
        ExprKind::Opaque {
            name: Rc::from(label),
            rendered: Rc::from(rendered.as_str()),
            prec: item.get_precedence(),
        },
        item.get_line(),
    )
}

/// Converts an optional old type item (Java
/// `TypeItem`/`UnboundedTypeItem` -> IR `TypeExpr`).
pub fn convert_ty(item: &dyn GraphTargetItem) -> Option<TypeExpr> {
    if item.as_any().downcast_ref::<UnboundedTypeItem>().is_some() {
        return None;
    }
    let text = crate::flash::abc::avm2::model::avm2_item::render_item_empty(item);
    if text.is_empty() {
        None
    } else if let Some(type_item) = item
        .as_any()
        .downcast_ref::<crate::graph::type_item::TypeItem>()
    {
        Some(TypeExpr::type_item(
            &text,
            super::query::canonical_type_key_from_item(type_item),
        ))
    } else {
        Some(TypeExpr::new(&text))
    }
}

/// Converts an optional boxed type item.
#[must_use]
pub fn convert_ty_opt(item: Option<&dyn GraphTargetItem>) -> Option<TypeExpr> {
    item.and_then(convert_ty)
}

/// Records one old-vs-new eval cross-check.
#[allow(
    clippy::float_cmp,
    reason = "NaN-aware Ecma equality (Java == semantics)"
)]
pub fn check_eval(
    ctx: &mut ConvertCtx<'_>,
    item: &dyn GraphTargetItem,
    label: &str,
    converted: &ExprRef,
) {
    if !ctx.check_eval {
        return;
    }
    ctx.report.eval_checks += 1;
    let old = item.get_result();
    let new = eval::eval_const(converted, &mut ctx.eval);
    let equal = match (&old, &new) {
        (Some(EcmaValue::Number(a)), Some(EcmaValue::Number(b))) => {
            a == b || (a.is_nan() && b.is_nan())
        }
        _ => old == new,
    };
    if !equal {
        ctx.report.eval_mismatches += 1;
        if ctx.report.eval_mismatch_examples.len() < 30 {
            ctx.report
                .eval_mismatch_examples
                .push(format!("{label}: old={old:?} new={new:?}"));
        }
    }
}

/// Recorded IR of a Dup-family item (`DuplicateItem` or
/// `DuplicateSourceItem`), when the stack recorded one.
fn recorded_dup_ir(item: &dyn GraphTargetItem) -> Option<ExprRef> {
    use crate::graph::model::duplicate_item::DuplicateItem;
    use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
    let any = item.as_any();
    if any.downcast_ref::<DuplicateItem>().is_none()
        && any.downcast_ref::<DuplicateSourceItem>().is_none()
    {
        return None;
    }
    item.base().recorded_ir.clone()
}

/// Converts an old item to an expression, dispatching over
/// the family modules; unknown nodes fall back to counted
/// opaque captures.
pub fn convert_expr(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> ExprRef {
    super::counters::add_conversion();
    // Dup chains: the stack recorded the dup target IR when
    // the DuplicateItem/DuplicateSourceItem was created; share
    // that node instead of re-walking the old subtree per
    // reference (the old walk exhausted the budget on idx17866).
    if let Some(ir) = recorded_dup_ir(item) {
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

/// Fallback label for unmodelled types (arm labels are
/// preferred; this keys the report by concrete type id).
#[must_use]
pub fn expr_label(item: &dyn GraphTargetItem) -> String {
    // Concrete type name is the first token of the
    // derived Debug output (throwaway converter; S4
    // deletes this with the converter).
    let dbg = format!("{item:?}");
    dbg.split([' ', '{', '('])
        .next()
        .unwrap_or("unknown")
        .to_string()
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
