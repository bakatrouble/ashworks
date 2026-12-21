// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: member-access conversion (split of
//! `convert/expr.rs`).

use std::rc::Rc;

use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;

use super::{ConvertCtx, convert_expr, convert_ty_opt, opaque};
use crate::ir::expr::{ExprKind, TypeExpr};
use crate::ir::{Expr, ExprRef};

/// Unwraps duplicate wrappers through the base value slot.
#[expect(clippy::expect_used, reason = "holder was just assigned above")]
pub(super) fn unwrap_dup_ref(item: &dyn GraphTargetItem) -> crate::graph::item_arena::ItemRc {
    let mut holder: Option<crate::graph::item_arena::ItemRc> = None;
    let mut current: &dyn GraphTargetItem = item;
    while let Some(rc) = current
        .base()
        .value
        .and_then(crate::graph::item_arena::item_rc)
    {
        // Only duplicate-family wrappers chain this way in
        // practice; base-value unwrapping matches
        // through_duplicate_ref for the temp wrappers.
        if current.as_any().type_id()
            == std::any::TypeId::of::<crate::graph::model::duplicate_item::DuplicateItem>()
            || current.as_any().type_id()
                == std::any::TypeId::of::<
                    crate::graph::model::duplicate_source_item::DuplicateSourceItem,
                >()
        {
            holder = Some(rc);
            current = &***holder.as_ref().expect("just set");
        } else {
            break;
        }
    }
    match holder.clone() {
        Some(rc) => rc,
        None => std::rc::Rc::new(current.clone_box()),
    }
}

/// `formatProperty` empty-base detection (findproperty chain).
#[expect(clippy::expect_used, reason = "unit arena installed by callers")]
fn base_is_empty_chain(object: &dyn GraphTargetItem) -> bool {
    if unwrap_dup_ref(object)
        .as_any()
        .downcast_ref::<FindPropertyAvm2Item>()
        .is_some()
    {
        return true;
    }
    if let Some(reg) = object.as_any().downcast_ref::<LocalRegAvm2Item>()
        && let Some(computed) = &reg.computed_value
        && let Some(through) = crate::graph::item_arena::with_item(*computed, |item| {
            item.get_through_not_compilable(crate::graph::item_arena::alloc_current(
                crate::graph::item_arena::clone_id(*computed),
            ))
        })
        .expect("unit arena installed")
        && crate::graph::unit_arena::must_rc(through)
            .as_any()
            .downcast_ref::<FindPropertyAvm2Item>()
            .is_some()
    {
        return true;
    }
    false
}

/// Runtime name/namespace items of a full multiname
/// (retained for traversals; printing uses the display).
fn name_items(
    ctx: &mut ConvertCtx<'_>,
    full: &FullMultinameAvm2Item,
) -> (Option<ExprRef>, Option<ExprRef>) {
    (
        full.name.as_ref().map(|n| convert_expr(ctx, *n)),
        full.namespace.as_ref().map(|n| convert_expr(ctx, *n)),
    )
}

/// Converts `object.property` access (GetProperty shape).
#[expect(clippy::too_many_lines, reason = "formatProperty algorithm kept whole")]
pub(super) fn convert_member_like(
    ctx: &mut ConvertCtx<'_>,
    whole: crate::graph::item_arena::ItemId,
    object: crate::graph::item_arena::ItemId,
    property: crate::graph::item_arena::ItemId,
    null_cond: bool,
    type_item: Option<crate::graph::item_arena::ItemId>,
    call_type: Option<crate::graph::item_arena::ItemId>,
) -> ExprRef {
    let whole_rc = crate::graph::unit_arena::must_rc(whole);
    let whole = &**whole_rc;
    let object_id = object;
    let property_id = property;
    let object_rc = crate::graph::unit_arena::must_rc(object);
    let object = &**object_rc;
    let property_rc = crate::graph::unit_arena::must_rc(property);
    let property = &**property_rc;
    if base_is_empty_chain(object) {
        let display = {
            let synthetic = GetPropertyAvm2Item::new(
                None,
                None,
                crate::graph::item_arena::alloc_current(object.clone_box()),
                crate::graph::item_arena::alloc_current(property.clone_box()),
                None,
                None,
                false,
            );
            ctx.render_text(&synthetic)
        };
        ctx.report.name_captured += 1;
        let (name, namespace) = property
            .as_any()
            .downcast_ref::<FullMultinameAvm2Item>()
            .map_or((None, None), |f| name_items(ctx, f));
        return Expr::at(
            ExprKind::Member {
                base: None,
                display: Rc::from(display.as_str()),
                dot: false,
                null_cond: false,
                eval_name: property
                    .as_any()
                    .downcast_ref::<FullMultinameAvm2Item>()
                    .and_then(|f| f.resolved_multiname_name.clone())
                    .map(|s| Rc::from(s.as_str())),
                ty: convert_ty_opt(type_item),
                call_type: convert_ty_opt(call_type),
                name,
                namespace,
            },
            whole.get_line(),
        );
    }
    let Some(full) = property.as_any().downcast_ref::<FullMultinameAvm2Item>() else {
        let base = convert_expr(ctx, object_id);
        let index = convert_expr(ctx, property_id);
        return Expr::at(ExprKind::Index { base, index }, whole.get_line());
    };
    // E4X attribute QName form (format_property.rs:321)
    // is not modelled in S2: counted opaque fallback.
    let constants = ctx.ld().constants_avm2.as_deref();
    let idx = full.multiname_index;
    let is_attribute = constants.is_some_and(|c| {
        idx >= 0 && idx < c.get_multiname_count() && c.multiname_is_attribute(idx)
    });
    if is_attribute && full.namespace.is_some() {
        return opaque(ctx, whole, "GetPropertyAttrQName");
    }
    let base = convert_expr(ctx, object_id);
    // Dynamic runtime name without a runtime namespace
    // (`obj[expr]`, MultinameL): convert to a plain
    // index access over the converted name expression.
    // Baking the legacy-rendered display text here would
    // freeze unresolved pop items as `§§pop()` before
    // pop resolution runs; the index form resolves and
    // renders from the live IR expression.
    if full.namespace.is_none()
        && !is_attribute
        && let Some(name_item) = &full.name
        && !matches!(base.kind, ExprKind::Empty)
    {
        let index = convert_expr(ctx, *name_item);
        return Expr::at(ExprKind::Index { base, index }, whole.get_line());
    }
    if matches!(base.kind, ExprKind::Empty) {
        let display = {
            let synthetic = GetPropertyAvm2Item::new(
                None,
                None,
                crate::graph::item_arena::alloc_current(object.clone_box()),
                crate::graph::item_arena::alloc_current(property.clone_box()),
                None,
                None,
                false,
            );
            ctx.render_text(&synthetic)
        };
        ctx.report.name_captured += 1;
        let (name, namespace) = name_items(ctx, full);
        return Expr::at(
            ExprKind::Member {
                base: None,
                display: Rc::from(display.as_str()),
                dot: false,
                null_cond: false,
                eval_name: full
                    .resolved_multiname_name
                    .clone()
                    .map(|s| Rc::from(s.as_str())),
                ty: convert_ty_opt(type_item),
                call_type: convert_ty_opt(call_type),
                name,
                namespace,
            },
            whole.get_line(),
        );
    }
    // Display via tokens_full(after_dot=true) — the
    // formatProperty non-empty context.
    let parent_type = object.return_type();
    let display = {
        let mut ld = ctx.ld().clone();
        ld.generated_namespaces = Some(ctx.gen_ns.clone());
        full.tokens_full(
            &ld,
            true,
            Some(&**crate::graph::unit_arena::must_rc(parent_type)),
            false,
        )
        .render_as3()
    };
    ctx.report.name_captured += 1;
    let dot = !(full.name.is_some() && full.namespace.is_none() && !is_attribute);
    // NaN/undefined return-type special (GetProperty
    // return_type, get_property_avm2_item.rs).
    let ty = nan_undefined_ty(object, property).or_else(|| convert_ty_opt(type_item));
    let (name, namespace) = name_items(ctx, full);
    Expr::at(
        ExprKind::Member {
            base: Some(base),
            display: Rc::from(display.as_str()),
            dot,
            null_cond,
            eval_name: full
                .resolved_multiname_name
                .clone()
                .map(|s| Rc::from(s.as_str())),
            ty,
            call_type: convert_ty_opt(call_type),
            name,
            namespace,
        },
        whole.get_line(),
    )
}

fn nan_undefined_ty(
    object: &dyn GraphTargetItem,
    property: &dyn GraphTargetItem,
) -> Option<TypeExpr> {
    let fp = object.as_any().downcast_ref::<FindPropertyAvm2Item>()?;
    let fm_rc = crate::graph::unit_arena::must_rc(fp.property_name);
    let fm = fm_rc.as_any().downcast_ref::<FullMultinameAvm2Item>()?;
    if !crate::graph::graph_target_item::objects_value_equals(property, fm) {
        return None;
    }
    match fm.resolved_multiname_name.as_deref() {
        Some("NaN") => Some(TypeExpr::type_item(
            "Number",
            crate::ir::query::canonical_type_key("Number").unwrap_or_default(),
        )),
        Some("undefined") => Some(TypeExpr::type_item(
            "undefined",
            crate::ir::query::canonical_type_key("undefined").unwrap_or_default(),
        )),
        _ => None,
    }
}
