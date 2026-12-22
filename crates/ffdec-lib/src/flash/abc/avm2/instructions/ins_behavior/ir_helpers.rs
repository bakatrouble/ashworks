// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR dual-carry helpers for `InsTranslateCtx` (
//! S3; split of `ins_behavior::mod`).

use crate::flash::abc::avm2::model::null_coalesce_avm2_item::NullCoalesceAvm2Item;
use std::rc::Rc;

use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
use crate::flash::abc::avm2::model::operations::as_type_avm2_item::AsTypeAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_and_avm2_item::BitAndAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_or_avm2_item::BitOrAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_xor_avm2_item::BitXorAvm2Item;
use crate::flash::abc::avm2::model::operations::divide_avm2_item::DivideAvm2Item;
use crate::flash::abc::avm2::model::operations::eq_avm2_item::EqAvm2Item;
use crate::flash::abc::avm2::model::operations::ge_avm2_item::GeAvm2Item;
use crate::flash::abc::avm2::model::operations::gt_avm2_item::GtAvm2Item;
use crate::flash::abc::avm2::model::operations::instance_of_avm2_item::InstanceOfAvm2Item;
use crate::flash::abc::avm2::model::operations::is_type_avm2_item::IsTypeAvm2Item;
use crate::flash::abc::avm2::model::operations::le_avm2_item::LeAvm2Item;
use crate::flash::abc::avm2::model::operations::lshift_avm2_item::LShiftAvm2Item;
use crate::flash::abc::avm2::model::operations::lt_avm2_item::LtAvm2Item;
use crate::flash::abc::avm2::model::operations::modulo_avm2_item::ModuloAvm2Item;
use crate::flash::abc::avm2::model::operations::multiply_avm2_item::MultiplyAvm2Item;
use crate::flash::abc::avm2::model::operations::neq_avm2_item::NeqAvm2Item;
use crate::flash::abc::avm2::model::operations::rshift_avm2_item::RShiftAvm2Item;
use crate::flash::abc::avm2::model::operations::strict_eq_avm2_item::StrictEqAvm2Item;
use crate::flash::abc::avm2::model::operations::strict_neq_avm2_item::StrictNeqAvm2Item;
use crate::flash::abc::avm2::model::operations::subtract_avm2_item::SubtractAvm2Item;
use crate::flash::abc::avm2::model::operations::urshift_avm2_item::URShiftAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::ir::convert::size::COMPUTED_LIMIT;
use crate::ir::convert::{ConvertCtx, convert_expr};
use crate::ir::{BinOp, Dialect, Expr, ExprKind, ExprRef, TypeExpr, UnOp};

use super::InsTranslateCtx;

/// Operand coerces of a concrete binary-op item, read
/// from its `BinaryOpItemBase` (`None` off-family).
fn coerces_of(old_id: crate::graph::item_arena::ItemId) -> (Option<String>, Option<String>) {
    crate::graph::item_arena::with_item(old_id, |old| coerces_of_inner(old)).unwrap_or_default()
}

fn coerces_of_inner<T: GraphTargetItem + ?Sized>(old: &T) -> (Option<String>, Option<String>) {
    let any = old.as_any();
    let base: Option<&BinaryOpItemBase> = any
        .downcast_ref::<AddAvm2Item>()
        .map(AddAvm2Item::binary_base)
        .or_else(|| {
            any.downcast_ref::<SubtractAvm2Item>()
                .map(SubtractAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<MultiplyAvm2Item>()
                .map(MultiplyAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<DivideAvm2Item>()
                .map(DivideAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<ModuloAvm2Item>()
                .map(ModuloAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<EqAvm2Item>()
                .map(EqAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<StrictEqAvm2Item>()
                .map(StrictEqAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<NeqAvm2Item>()
                .map(NeqAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<StrictNeqAvm2Item>()
                .map(StrictNeqAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<LtAvm2Item>()
                .map(LtAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<LeAvm2Item>()
                .map(LeAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<GtAvm2Item>()
                .map(GtAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<GeAvm2Item>()
                .map(GeAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<BitAndAvm2Item>()
                .map(BitAndAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<BitOrAvm2Item>()
                .map(BitOrAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<BitXorAvm2Item>()
                .map(BitXorAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<LShiftAvm2Item>()
                .map(LShiftAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<RShiftAvm2Item>()
                .map(RShiftAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<URShiftAvm2Item>()
                .map(URShiftAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<AsTypeAvm2Item>()
                .map(AsTypeAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<IsTypeAvm2Item>()
                .map(IsTypeAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<InstanceOfAvm2Item>()
                .map(InstanceOfAvm2Item::binary_base)
        })
        .or_else(|| {
            any.downcast_ref::<NullCoalesceAvm2Item>()
                .map(NullCoalesceAvm2Item::binary_base)
        })
        .or_else(|| any.downcast_ref::<BinaryOpItemBase>());
    match base {
        Some(base) => (base.coerce_left.clone(), base.coerce_right.clone()),
        None => (None, None),
    }
}

impl InsTranslateCtx<'_> {
    /// `push_binary_ir` with coerces read from the old
    /// item (compact call sites in instruction bodies).
    pub fn push_binary_auto(
        &mut self,
        op: BinOp,
        left: ExprRef,
        right: ExprRef,
        old: crate::graph::item_arena::ItemId,
    ) {
        let (coerce_left, coerce_right) = coerces_of(old);
        self.push_binary_ir(op, left, right, coerce_left, coerce_right, old);
    }

    /// Pops a required operand (Java `stack.pop()`
    /// assumed non-empty with a path set).
    #[expect(
        clippy::expect_used,
        reason = "Java stack.pop() assumes a non-empty operand stack"
    )]
    pub fn pop_required(&mut self) -> crate::graph::item_arena::ItemId {
        // Java `pop()` recovery over the aliased output list:
        // `finishBlock(output)` drains stack values into the
        // instruction output list, and a later pop recovers
        // them (`moveToStack`/`popFromOutput`) instead of
        // underflowing. The flip keeps that list separate
        // from the connected list `pop()` scans, so retry it
        // here when the connected recovery underflowed (the
        // fallback pop was minted: `empty_pop_count` moved).
        if self.stack.is_empty() {
            self.stack.move_to_stack(self.output);
        }
        let pops_before = self.stack.empty_pop_count;
        let popped = self
            .stack
            .pop()
            .expect("operand stack underflow in instruction translate");
        if self.stack.empty_pop_count > pops_before
            && let Some(recovered) = self.stack.pop_from_output_boxes(self.output)
        {
            self.stack.empty_pop_count = pops_before;
            return recovered;
        }
        popped
    }

    /// Pops an operand as (old item, IR) for flipped
    /// producers: recorded IR when present,
    /// else converts the popped old item on demand with
    /// this stack's converter state carried across pops.
    #[expect(
        clippy::expect_used,
        reason = "Java stack.pop() assumes a non-empty operand stack"
    )]
    pub fn pop_entry_required(&mut self) -> (crate::graph::item_arena::ItemId, ExprRef) {
        // Java `pop()` recovery over the aliased output list
        // (see `pop_required`): retry the instruction output
        // list `finishBlock` drained into when the connected
        // recovery underflowed to a fallback pop.
        if self.stack.is_empty() {
            self.stack.move_to_stack(self.output);
        }
        let pops_before = self.stack.empty_pop_count;
        let (mut old, ir) = self
            .stack
            .pop_entry_impl()
            .expect("operand stack underflow in instruction translate");
        let mut ir = ir;
        if self.stack.empty_pop_count > pops_before
            && let Some(recovered) = self.stack.pop_from_output_boxes(self.output)
        {
            self.stack.empty_pop_count = pops_before;
            old = recovered;
            ir = None;
        }
        if let Some(ir) = ir {
            return (old, ir);
        }
        let mut cctx = ConvertCtx::new(self.local_data, Dialect::As3);
        cctx.gen_ns.clone_from(&self.stack.ir_gen_ns);
        cctx.memo = Some(&mut self.stack.ir_memo);
        cctx.computed_limit = Some(COMPUTED_LIMIT);
        cctx.budget = Some(crate::ir::convert::PROD_CONVERSION_BUDGET);
        let converted = convert_expr(&mut cctx, old);
        self.stack.ir_gen_ns.clone_from(&cctx.gen_ns);
        (old, converted)
    }

    /// Pushes a flipped binary operation: IR built from
    /// the recorded operand IRs (identity sharing kept),
    /// old item as transitional fallback.
    pub fn push_binary_ir(
        &mut self,
        op: BinOp,
        left: ExprRef,
        right: ExprRef,
        coerce_left: Option<String>,
        coerce_right: Option<String>,
        old: crate::graph::item_arena::ItemId,
    ) {
        let line = crate::graph::item_arena::with_item(old, |i| i.get_line()).unwrap_or_default();
        let ir = Expr::at(
            ExprKind::Binary {
                op,
                left,
                right,
                coerce_left: coerce_left.map(|s| Rc::from(s.as_str())),
                coerce_right: coerce_right.map(|s| Rc::from(s.as_str())),
            },
            line,
        );
        self.stack.push_ir(old, ir);
    }

    /// Pushes a flipped increment/decrement amount
    /// operation (`value + 1` print form; see
    /// [`Self::push_binary_ir`]).
    pub fn push_inc_amt_ir(
        &mut self,
        increment: bool,
        operand: ExprRef,
        integer: bool,
        value_is_int: bool,
        old: crate::graph::item_arena::ItemId,
    ) {
        let line = crate::graph::item_arena::with_item(old, |i| i.get_line()).unwrap_or_default();
        let ir = Expr::at(
            ExprKind::IncAmt {
                value: operand,
                increment,
                integer,
                value_is_int,
            },
            line,
        );
        self.stack.push_ir(old, ir);
    }

    /// Pushes a flipped unary operation (see
    /// [`Self::push_binary_ir`]).
    pub fn push_unary_ir(
        &mut self,
        op: UnOp,
        operand: ExprRef,
        ty: Option<TypeExpr>,
        old: crate::graph::item_arena::ItemId,
    ) {
        let line = crate::graph::item_arena::with_item(old, |i| i.get_line()).unwrap_or_default();
        let ir = Expr::at(ExprKind::Unary { op, operand, ty }, line);
        self.stack.push_ir(old, ir);
    }

    /// `push_inc_amt_ir` with `integer`/`value_is_int`
    /// read from the old Increment/Decrement item.
    pub fn push_inc_amt_auto(
        &mut self,
        increment: bool,
        operand: ExprRef,
        old: crate::graph::item_arena::ItemId,
    ) {
        let (integer, value_is_int) = crate::graph::item_arena::with_item(old, |i| {
            let any = i.as_any();
            if let Some(item) = any.downcast_ref::<IncrementAvm2Item>() {
                (item.is_integer(), inc_value_is_int(item.get_value()))
            } else if let Some(item) = any.downcast_ref::<DecrementAvm2Item>() {
                (item.is_integer(), inc_value_is_int(item.get_value()))
            } else {
                (false, false)
            }
        })
        .unwrap_or_default();
        self.push_inc_amt_ir(increment, operand, integer, value_is_int, old);
    }
}

/// Whether an increment amount's base value return
/// type is `int` (IncrementAvm2Item print rule).
fn inc_value_is_int(value: Option<crate::graph::item_arena::ItemId>) -> bool {
    value.is_some_and(|__value_id| {
        crate::graph::item_arena::with_item(__value_id, |x| {
            let ret = x.return_type(__value_id);
            crate::graph::unit_arena::must_rc(ret)
                .as_any()
                .downcast_ref::<crate::graph::type_item::TypeItem>()
                .is_some_and(|t| t.type_eq(&crate::graph::type_item::TypeItem::int()))
        })
        .unwrap_or(false)
    })
}
