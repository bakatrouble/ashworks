// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: literals, locals, member/call/construct/super
//! families. Java `file:line` citations are in
//! the port-map rows; arm labels name the Java item class.

use std::rc::Rc;

use ash_abc_core::constant_pool::Multiname;

use crate::flash::abc::avm2::model::boolean_avm2_item::BooleanAvm2Item;
use crate::flash::abc::avm2::model::class_avm2_item::ClassAvm2Item;
use crate::flash::abc::avm2::model::d_nan_avm2_item::DNanAvm2Item;
use crate::flash::abc::avm2::model::decimal_value_avm2_item::DecimalValueAvm2Item;
use crate::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::float_value_avm2_item::FloatValueAvm2Item;
use crate::flash::abc::avm2::model::float4_value_avm2_item::Float4ValueAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::nan_avm2_item::NanAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use crate::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::integer_value_item::IntegerValueItem;
use crate::graph::model::integer_value_type_item::IntegerValueTypeItem;
use crate::graph::model::true_item::TrueItem;

use super::member::{convert_member_like, unwrap_dup_ref};
use super::{ConvertCtx, convert_expr, convert_ty_opt};
use crate::ir::expr::{ExprKind, Lit, TypeExpr};
use crate::ir::{Expr, ExprRef};

type ConvResult = Option<(&'static str, ExprRef)>;

pub(super) fn lit(kind: ExprKind, item: &dyn GraphTargetItem) -> ExprRef {
    Expr::at(kind, item.get_line())
}

/// Family dispatch: literals/locals/member/call/super.
#[expect(
    clippy::too_many_lines,
    reason = "converter dispatch chain (one arm per Java item family)"
)]
pub(super) fn convert_family(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> ConvResult {
    let any = item.as_any();
    if let Some(v) = any.downcast_ref::<ClassAvm2Item>() {
        let text =
            crate::flash::abc::types::traits::trait_convert::decl_tokens::items::class_item_text(
                v,
                ctx.ld(),
            )?;
        return Some((
            "ClassAvm2Item",
            lit(
                ExprKind::NameExpr {
                    text: Rc::from(text.as_str()),
                    name: None,
                    namespace: None,
                },
                item,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<IntegerValueAvm2Item>() {
        let formatted = ctx.render_text(item);
        return Some((
            "IntegerValueAvm2Item",
            lit(
                ExprKind::Lit(Lit::Int(
                    v.value,
                    Rc::from(formatted.as_str()),
                    item.get_precedence()
                        == crate::graph::graph_target_item::PRECEDENCE_MULTIPLICATIVE,
                )),
                item,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<DoubleValueAvm2Item>() {
        return Some((
            "DoubleValueAvm2Item",
            lit(ExprKind::Lit(Lit::Number(v.value)), item),
        ));
    }
    if let Some(v) = any.downcast_ref::<FloatValueAvm2Item>() {
        return Some((
            "FloatValueAvm2Item",
            lit(ExprKind::Lit(Lit::Float(v.value)), item),
        ));
    }
    if let Some(v) = any.downcast_ref::<DecimalValueAvm2Item>() {
        return Some((
            "DecimalValueAvm2Item",
            lit(
                ExprKind::Lit(Lit::Decimal(Rc::from(
                    v.value.to_action_script_string().as_str(),
                ))),
                item,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<Float4ValueAvm2Item>() {
        return Some((
            "Float4ValueAvm2Item",
            lit(ExprKind::Lit(Lit::Float4(v.value)), item),
        ));
    }
    if let Some(v) = any.downcast_ref::<StringAvm2Item>() {
        return Some((
            "StringAvm2Item",
            lit(ExprKind::Lit(Lit::Str(Rc::from(v.value.as_str()))), item),
        ));
    }
    if let Some(v) = any.downcast_ref::<BooleanAvm2Item>() {
        return Some((
            "BooleanAvm2Item",
            lit(ExprKind::Lit(Lit::Bool(v.value)), item),
        ));
    }
    if any.downcast_ref::<NullAvm2Item>().is_some() {
        return Some(("NullAvm2Item", lit(ExprKind::Lit(Lit::Null), item)));
    }
    if any.downcast_ref::<UndefinedAvm2Item>().is_some() {
        return Some((
            "UndefinedAvm2Item",
            lit(ExprKind::Lit(Lit::Undefined), item),
        ));
    }
    if any.downcast_ref::<NanAvm2Item>().is_some() {
        return Some(("NanAvm2Item", lit(ExprKind::Lit(Lit::NaN), item)));
    }
    if any.downcast_ref::<DNanAvm2Item>().is_some() {
        return Some(("DNanAvm2Item", lit(ExprKind::Lit(Lit::DecimalNaN), item)));
    }
    if any.downcast_ref::<TrueItem>().is_some() {
        return Some(("TrueItem", lit(ExprKind::Lit(Lit::Bool(true)), item)));
    }
    if any.downcast_ref::<FalseItem>().is_some() {
        return Some(("FalseItem", lit(ExprKind::Lit(Lit::Bool(false)), item)));
    }
    if let Some(v) = any.downcast_ref::<IntegerValueItem>() {
        return Some((
            "IntegerValueItem",
            lit(
                ExprKind::Lit(Lit::Int(
                    v.int_value(),
                    Rc::from(v.int_value().to_string().as_str()),
                    item.get_precedence()
                        == crate::graph::graph_target_item::PRECEDENCE_MULTIPLICATIVE,
                )),
                item,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<LocalRegAvm2Item>() {
        // Production guard (ctx.computed_limit): skip
        // unfolding oversized computed DAGs (see
        // convert::size); dual tests convert unlimited.
        let computed = v.computed_ir.clone().or_else(|| {
            v.computed_value.as_ref().and_then(|c| {
                if ctx.computed_limit.is_some_and(|limit| {
                    super::size::unfolded_size_capped(c.as_ref(), limit) > limit
                }) {
                    crate::ir::counters::add_computed_skip();
                    None
                } else {
                    Some(super::convert_memoized(ctx, c))
                }
            })
        });
        return Some((
            "LocalRegAvm2Item",
            lit(
                ExprKind::Local {
                    reg: v.reg_index,
                    computed,
                    ty: convert_ty_opt(
                        v.type_item
                            .and_then(crate::graph::item_arena::item_rc)
                            .as_ref()
                            .map(|rc| &***rc),
                    ),
                    declared_ty: None,
                },
                item,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<ThisAvm2Item>() {
        let display = ctx.render_text(item);
        ctx.report.name_captured += 1;
        return Some((
            "ThisAvm2Item",
            lit(
                ExprKind::This {
                    display: Rc::from(display.as_str()),
                    class_last: v.class_name.as_ref().map(|c| Rc::from(c.get_last())),
                    basic_object: v.basic_object,
                    ty: v
                        .class_name
                        .as_ref()
                        .map(|c| TypeExpr::new(&c.to_raw_string())),
                },
                item,
            ),
        ));
    }
    if any.downcast_ref::<GlobalAvm2Item>().is_some() {
        return Some(("GlobalAvm2Item", lit(ExprKind::Global, item)));
    }
    if let Some(v) = any.downcast_ref::<GetLexAvm2Item>() {
        let display = ctx.render_text(item);
        ctx.report.name_captured += 1;
        return Some((
            "GetLexAvm2Item",
            lit(
                ExprKind::GetLex {
                    display: Rc::from(display.as_str()),
                    raw: Rc::from(v.get_raw_property_name().as_str()),
                    ty: convert_ty_opt(
                        v.type_item
                            .and_then(crate::graph::item_arena::item_rc)
                            .as_ref()
                            .map(|rc| &***rc),
                    ),
                    call_type: convert_ty_opt(
                        v.call_type
                            .and_then(crate::graph::item_arena::item_rc)
                            .as_ref()
                            .map(|rc| &***rc),
                    ),
                },
                item,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<GetSlotAvm2Item>() {
        let display = v.get_name_as_str(ctx.ld());
        ctx.report.name_captured += 1;
        let scope = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.scope));
        return Some((
            "GetSlotAvm2Item",
            lit(
                ExprKind::Slot {
                    display: Rc::from(display.as_str()),
                    slot_index: v.slot_index,
                    slot_name_index: v.slot_name_index.unwrap_or(-1),
                    scope: Some(scope),
                    slot_object: Some(convert_expr(
                        ctx,
                        &**crate::graph::unit_arena::must_rc(v.slot_object),
                    )),
                    ty: convert_ty_opt(
                        v.slot_type
                            .and_then(crate::graph::item_arena::item_rc)
                            .as_ref()
                            .map(|rc| &***rc),
                    ),
                    declared_ty: None,
                },
                item,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<GetPropertyAvm2Item>() {
        let converted = convert_member_like(
            ctx,
            item,
            &**crate::graph::unit_arena::must_rc(v.object),
            &**crate::graph::unit_arena::must_rc(v.property_name),
            v.null_condition,
            v.type_item
                .and_then(crate::graph::item_arena::item_rc)
                .as_ref()
                .map(|rc| &***rc),
            v.call_type
                .and_then(crate::graph::item_arena::item_rc)
                .as_ref()
                .map(|rc| &***rc),
        );
        return Some(("GetPropertyAvm2Item", converted));
    }
    super::expr_call::convert_family(ctx, item)
}
/// Super receiver prefix (omitted for `this`/findproperty).
pub(super) fn super_prefix(
    ctx: &mut ConvertCtx<'_>,
    receiver: &dyn GraphTargetItem,
) -> Option<ExprRef> {
    if crate::flash::abc::avm2::model::avm2_item::render_item_empty(receiver) == "this" {
        return None;
    }
    if unwrap_dup_ref(receiver)
        .as_any()
        .downcast_ref::<FindPropertyAvm2Item>()
        .is_some()
    {
        return None;
    }
    Some(convert_expr(ctx, receiver))
}

/// `getDefinitionByName` construct callee detection
/// (get_definition.rs:16-74).
pub(super) fn try_getdef(ctx: &mut ConvertCtx<'_>, fm: &FullMultinameAvm2Item) -> Option<ExprRef> {
    if fm.multiname_index <= 0 {
        return None;
    }
    let constants = ctx.ld().constants_avm2.as_ref()?;
    let Multiname::MultinameL { ns_set } = constants.get_multiname(fm.multiname_index)? else {
        return None;
    };
    if constants
        .namespace_set(i32::try_from(*ns_set).unwrap_or(i32::MAX))
        .len()
        != 1
    {
        return None;
    }
    let qualified = ctx.ld().fully_qualified_names.iter().any(|q| {
        *q == crate::graph::dotted_chain::DottedChain::parse_no_suffix(Some(
            "flash.utils.getDefinitionByName",
        ))
    });
    let ns_prefix = constants
        .multiname_single_namespace(fm.multiname_index)
        .and_then(|(_, name_index)| {
            if name_index == 0 {
                None
            } else {
                let text = constants
                    .namespace_name_by_name_index(name_index)
                    .to_raw_string();
                if text.is_empty() {
                    None
                } else {
                    Some(Rc::from(text.as_str()))
                }
            }
        });
    let name = fm.name.as_ref().map_or_else(
        || Expr::new(ExprKind::Empty),
        |n| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*n)),
    );
    Some(Expr::new(ExprKind::GetDefByName {
        qualified,
        ns_prefix,
        name,
    }))
}
