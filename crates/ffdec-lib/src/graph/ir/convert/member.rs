// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: member-access conversion (split of
//! `convert/expr.rs`).

use std::rc::Rc;

use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;

use super::{ConvertCtx, convert_expr, convert_ty_opt, opaque};
use crate::graph::graph_target_item::objects_value_equals;
use crate::graph::ir::expr::{ExprKind, TypeExpr};
use crate::graph::ir::query::canonical_type_key;
use crate::graph::ir::{Expr, ExprRef};
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::must_with_item;
use crate::graph::item_arena::with_item;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::local_data::LocalDataParts;
use crate::graph::type_item::TypeItem;
use crate::graph::unit_arena::must_rc;

/// Unwraps duplicate wrappers through the base value slot.
pub(super) fn unwrap_dup_ref(item: ItemId) -> ItemRc {
    let mut current_id = item;
    loop {
        let rc = must_rc(current_id);
        // Only duplicate-family wrappers chain this way in
        // practice; base-value unwrapping matches
        // through_duplicate_ref for the temp wrappers.
        let is_dup = rc.as_item::<DuplicateItem>().is_some()
            || rc.as_item::<DuplicateSourceItem>().is_some();
        match (is_dup, rc.base().value) {
            (true, Some(next_id)) => current_id = next_id,
            _ => return rc,
        }
    }
}

/// `formatProperty` empty-base detection (findproperty chain).
fn base_is_empty_chain(object: ItemId) -> bool {
    if unwrap_dup_ref(object)
        .as_item::<FindPropertyAvm2Item>()
        .is_some()
    {
        return true;
    }
    let object_rc = must_rc(object);
    if let Some(reg) = object_rc.as_item::<LocalRegAvm2Item>()
        && let Some(computed) = &reg.computed_value
        && let Some(through) =
            must_with_item(*computed, |item| item.get_through_not_compilable(*computed))
        && must_rc(through).as_item::<FindPropertyAvm2Item>().is_some()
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
pub(super) fn convert_member_like(
    ctx: &mut ConvertCtx<'_>,
    whole: ItemId,
    object: ItemId,
    property: ItemId,
    null_cond: bool,
    type_item: Option<ItemId>,
    call_type: Option<ItemId>,
) -> ExprRef {
    let whole_id = whole;
    let whole_rc = must_rc(whole);
    let whole = &*whole_rc;
    let object_id = object;
    let property_id = property;
    let property_rc = must_rc(property);
    let property = &*property_rc;
    if base_is_empty_chain(object_id) {
        let display = {
            let synthetic =
                GetPropertyAvm2Item::new(None, None, object_id, property_id, None, None, false);
            ctx.render_item(alloc_current(Box::new(synthetic)))
        };
        ctx.report.name_captured += 1;
        let (name, namespace) = property
            .as_item::<FullMultinameAvm2Item>()
            .map_or((None, None), |f| name_items(ctx, f));
        return Expr::at(
            ExprKind::Member {
                base: None,
                display: Rc::from(display.as_str()),
                dot: false,
                null_cond: false,
                eval_name: property
                    .as_item::<FullMultinameAvm2Item>()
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
    let Some(full) = property.as_item::<FullMultinameAvm2Item>() else {
        let base = convert_expr(ctx, object_id);
        let index = convert_expr(ctx, property_id);
        return Expr::at(ExprKind::Index { base, index }, whole.get_line());
    };
    convert_member_multiname(
        ctx,
        ConvertMemberMultinameInputs {
            whole_id,
            whole_line: whole.get_line(),
            object_id,
            property_id,
            null_cond,
            type_item,
            call_type,
        },
        full,
    )
}

/// Arguments for [`convert_member_tail`].
#[derive(Clone, Copy)]
struct ConvertMemberMultinameInputs {
    whole_id: ItemId,
    whole_line: i32,
    object_id: ItemId,
    property_id: ItemId,
    null_cond: bool,
    type_item: Option<ItemId>,
    call_type: Option<ItemId>,
}

/// Multiname tail of [`convert_member_like`].
fn convert_member_multiname(
    ctx: &mut ConvertCtx<'_>,
    args: ConvertMemberMultinameInputs,
    full: &FullMultinameAvm2Item,
) -> ExprRef {
    let ConvertMemberMultinameInputs {
        whole_id,
        whole_line,
        object_id,
        property_id,
        null_cond,
        type_item,
        call_type,
    } = args;
    // E4X attribute QName form (format_property.rs:321)
    // is not modelled in S2: counted opaque fallback.
    let constants = ctx.shared().constants_avm2.as_deref();
    let idx = full.multiname_index;
    let is_attribute = constants.is_some_and(|c| {
        idx >= 0 && idx < c.get_multiname_count() && c.multiname_is_attribute(idx)
    });
    if is_attribute && full.namespace.is_some() {
        return opaque(ctx, whole_id, "GetPropertyAttrQName");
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
        return Expr::at(ExprKind::Index { base, index }, whole_line);
    }
    if matches!(base.kind, ExprKind::Empty) {
        let display = {
            let synthetic =
                GetPropertyAvm2Item::new(None, None, object_id, property_id, None, None, false);
            ctx.render_item(alloc_current(Box::new(synthetic)))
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
            whole_line,
        );
    }
    convert_member_final(
        ctx,
        ConvertMemberFinalInputs {
            base,
            object_id,
            property_id,
            type_item,
            call_type,
            null_cond,
            whole_line,
            is_attribute,
        },
        full,
    )
}

/// Arguments for [`convert_member_final`].
struct ConvertMemberFinalInputs {
    base: ExprRef,
    object_id: ItemId,
    property_id: ItemId,
    type_item: Option<ItemId>,
    call_type: Option<ItemId>,
    null_cond: bool,
    whole_line: i32,
    is_attribute: bool,
}

/// Final member construction of [`convert_member_tail`].
fn convert_member_final(
    ctx: &mut ConvertCtx<'_>,
    args: ConvertMemberFinalInputs,
    full: &FullMultinameAvm2Item,
) -> ExprRef {
    let ConvertMemberFinalInputs {
        base,
        object_id,
        property_id,
        type_item,
        call_type,
        null_cond,
        whole_line,
        is_attribute,
    } = args;
    // Display via tokens_full(after_dot=true) — the
    // formatProperty non-empty context.
    let parent_type = with_item(object_id, |item| item.return_type(object_id)).unwrap_or(object_id);
    let display = {
        let mut ld = LocalDataParts {
            shared: ctx.shared().clone(),
            state: ctx.state().clone(),
        };
        ld.shared.generated_namespaces = Some(Rc::new(ctx.gen_ns.clone()));
        let parent_rc = must_rc(parent_type);
        full.tokens_full(
            &ld.shared,
            &ld.state,
            true,
            parent_rc.as_item::<TypeItem>(),
            false,
        )
        .render_as3()
    };
    ctx.report.name_captured += 1;
    let dot = !(full.name.is_some() && full.namespace.is_none() && !is_attribute);
    // NaN/undefined return-type special (GetProperty
    // return_type, get_property_avm2_item.rs).
    let ty = nan_undefined_ty(object_id, property_id).or_else(|| convert_ty_opt(type_item));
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
        whole_line,
    )
}

fn nan_undefined_ty(object: ItemId, property: ItemId) -> Option<TypeExpr> {
    let object_rc = must_rc(object);
    let fp = object_rc.as_item::<FindPropertyAvm2Item>()?;
    let fm_rc = must_rc(fp.property_name);
    let fm = fm_rc.as_item::<FullMultinameAvm2Item>()?;
    if !objects_value_equals(property, fp.property_name) {
        return None;
    }
    match fm.resolved_multiname_name.as_deref() {
        Some("NaN") => Some(TypeExpr::type_item(
            "Number",
            canonical_type_key("Number").unwrap_or_default(),
        )),
        Some("undefined") => Some(TypeExpr::type_item(
            "undefined",
            canonical_type_key("undefined").unwrap_or_default(),
        )),
        _ => None,
    }
}
