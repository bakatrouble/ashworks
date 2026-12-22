// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: AS2 function/class/interface/store/define items.

use std::collections::HashSet;
use std::rc::Rc;

use crate::flash::action::model::action_item::{is_valid_name, print_identifier};
use crate::flash::action::model::as2_class_member_scope::As2ClassMemberScope;
use crate::flash::action::model::clauses::class_action_item::ClassActionItem;
use crate::flash::action::model::clauses::interface_action_item::InterfaceActionItem;
use crate::flash::action::model::clauses::without_global;
use crate::flash::action::model::define_local_action_item::DefineLocalActionItem;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::function_action_item::FunctionActionItem;
use crate::flash::action::model::get_member_action_item::GetMemberActionItem;
use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
use crate::flash::action::model::store_register_action_item::StoreRegisterActionItem;
use crate::flash::action::model::strict_pop_items::StrictModeActionItem;
use crate::flash::action::swf4::push::{PushValue, RegisterNumber};
use crate::graph::graph_target_item::GraphTargetItem;

use super::expr_as2::name_expr;
use super::stmt::convert_trimmed;
use super::{ConvertCtx, convert_expr};
use crate::ir::expr::{As2ClassMember, As2ClassMemberKind, ExprKind};
use crate::ir::{Expr, ExprRef};

mod class;

use class::{convert_class, convert_interface};

type ConvResult = Option<(&'static str, ExprRef)>;

/// Unquoted text of an item (Java `toStringNoQuotes` over the
/// converter's old-item view).
pub(super) fn no_quotes_text(
    ctx: &mut ConvertCtx<'_>,
    item_id: crate::graph::item_arena::ItemId,
) -> String {
    let item_rc = crate::graph::unit_arena::must_rc(item_id);
    let item = &**item_rc;
    if let Some(d) = item.as_any().downcast_ref::<DirectValueActionItem>() {
        return d.to_string_no_quotes(ctx.ld());
    }
    ctx.render_text(item_id)
}

/// `append_no_quotes` as an expression (direct values print raw).
fn no_quotes_expr(
    ctx: &mut ConvertCtx<'_>,
    item_id: crate::graph::item_arena::ItemId,
    line: i32,
) -> ExprRef {
    let item_rc = crate::graph::unit_arena::must_rc(item_id);
    let item = &**item_rc;
    if let Some(d) = item.as_any().downcast_ref::<DirectValueActionItem>() {
        return name_expr(&d.to_string_no_quotes(ctx.ld()), line);
    }
    convert_expr(ctx, item_id)
}

#[expect(
    clippy::expect_used,
    reason = "value set by constructor on these items"
)]
fn convert_store_register(
    ctx: &mut ConvertCtx<'_>,
    v: &StoreRegisterActionItem,
    line: i32,
) -> ExprRef {
    let name = print_identifier(&v.register.translate());
    let temporary = v.temporary;
    let hide_value = matches!(
        v.value()
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .map(|d| &d.value),
        Some(PushValue::Undefined)
    );
    let (value, compound, compound_value) = if temporary {
        (
            Some(convert_expr(
                ctx,
                v.base().value.expect("value set by constructor"),
            )),
            None,
            None,
        )
    } else if let Some(op) = &v.compound_operator {
        (
            None,
            Some(Rc::from(op.as_str())),
            v.compound_value.as_ref().map(|x| convert_expr(ctx, *x)),
        )
    } else {
        (
            Some(convert_expr(
                ctx,
                v.base().value.expect("value set by constructor"),
            )),
            None,
            None,
        )
    };
    Expr::at(
        ExprKind::As2Store {
            name: Rc::from(name.as_str()),
            define: v.define,
            temporary,
            hide_value,
            value,
            compound,
            compound_value,
        },
        line,
    )
}

const DEFINE_NAME_EXCEPTIONS: &[&str] = &[
    "this",
    "super",
    "true",
    "false",
    "NaN",
    "null",
    "newline",
    "Infinity",
    "undefined",
    "get",
    "set",
    "each",
];

fn convert_define_local(ctx: &mut ConvertCtx<'_>, v: &DefineLocalActionItem, line: i32) -> ExprRef {
    let name = if let Some(d) = crate::graph::unit_arena::must_rc(v.name)
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
    {
        let raw = d.to_string_no_quotes(ctx.ld());
        if d.is_string() && !is_valid_name(&raw, DEFINE_NAME_EXCEPTIONS) {
            name_expr(&print_identifier(&raw), line)
        } else if d.is_string() {
            name_expr(&raw, line)
        } else {
            convert_expr(ctx, v.name)
        }
    } else {
        convert_expr(ctx, v.name)
    };
    let value = match v.base().value {
        None => None,
        Some(value_id) => {
            let undefined = crate::graph::item_arena::with_item(value_id, |item| {
                item.as_any()
                    .downcast_ref::<DirectValueActionItem>()
                    .is_some_and(|d| matches!(d.value, PushValue::Undefined))
            })
            .unwrap_or_default();
            if undefined {
                None
            } else {
                Some(convert_expr(ctx, value_id))
            }
        }
    };
    Expr::at(ExprKind::As2VarDecl { name, value }, line)
}

fn convert_function(ctx: &mut ConvertCtx<'_>, v: &FunctionActionItem, line: i32) -> ExprRef {
    let mut fname = match &v.calculated_function_name {
        Some(id) => crate::graph::item_arena::current_arena().map_or_else(
            || v.function_name.clone(),
            |_arena| no_quotes_text(ctx, *id),
        ),
        None => v.function_name.clone(),
    };
    if v.is_getter && fname.starts_with("__get__") {
        fname = fname[7..].to_string();
    }
    if v.is_setter && fname.starts_with("__set__") {
        fname = fname[7..].to_string();
    }
    let has_name = v.calculated_function_name.is_some() || !v.function_name.is_empty();
    let name = has_name.then(|| {
        Rc::from(if is_valid_name(&fname, &[]) {
            fname.clone()
        } else {
            print_identifier(&fname)
        })
    });
    let params: Vec<Rc<str>> = v
        .param_names
        .iter()
        .enumerate()
        .map(|(index, pname)| {
            let resolved = if pname.is_empty() {
                match &v.param_registers {
                    Some(registers) => registers
                        .get(index)
                        .map_or_else(String::new, |reg| RegisterNumber::new(*reg).translate()),
                    None => {
                        RegisterNumber::new(v.reg_start + i32::try_from(index).unwrap_or(i32::MAX))
                            .translate()
                    }
                }
            } else {
                pname.clone()
            };
            let text = if is_valid_name(&resolved, &[]) {
                resolved
            } else {
                print_identifier(&resolved)
            };
            Rc::from(text.as_str())
        })
        .collect();
    let mut scoped = ctx.ld().clone();
    scoped.as2_class_member_scope = scoped
        .as2_class_member_scope
        .as_ref()
        .map(|s| s.for_function(v));
    let previous = ctx.set_scoped_ld(scoped);
    let body = match crate::graph::item_arena::current_arena() {
        Some(_) => convert_trimmed(ctx, &v.actions),
        None => Vec::new(),
    };
    ctx.restore_ld(previous);
    Expr::at(
        ExprKind::As2Function {
            name,
            getter: v.is_getter,
            setter: v.is_setter,
            params,
            body,
        },
        line,
    )
}

fn make_print_obfuscated(root: crate::graph::item_arena::ItemId) {
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let object_id = crate::graph::item_arena::with_item_mut(id, |current| {
            if let Some(member) = current.as_any_mut().downcast_mut::<GetMemberActionItem>() {
                member.print_obfuscated_member_name = true;
                Some(member.object)
            } else if let Some(variable) =
                current.as_any_mut().downcast_mut::<GetVariableActionItem>()
            {
                variable.print_obfuscated_name = true;
                None
            } else {
                None
            }
        })
        .flatten();
        if let Some(object_id) = object_id {
            stack.push(object_id);
        }
    }
}

pub(super) fn convert_family(
    ctx: &mut ConvertCtx<'_>,
    item_id: crate::graph::item_arena::ItemId,
) -> ConvResult {
    let item_rc = crate::graph::unit_arena::must_rc(item_id);
    let item = &**item_rc;
    let any = item.as_any();
    let line = item.get_line();
    if let Some(v) = any.downcast_ref::<StoreRegisterActionItem>() {
        return Some((
            "StoreRegisterActionItem",
            convert_store_register(ctx, v, line),
        ));
    }
    if let Some(v) =
        any.downcast_ref::<crate::flash::action::model::cast_op_action_item::CastOpActionItem>()
    {
        // Step-7 flip: structured conversion (was an
        // opaque text capture) so typed-catch parsing
        // can read cast operands after the print flip.
        let value = convert_expr(ctx, v.object);
        let mut ty =
            super::convert_ty(v.constructor).unwrap_or_else(|| crate::ir::TypeExpr::new("*"));
        let stripped = ty.name.trim_matches('"').to_string();
        if stripped != ty.name.as_ref() {
            ty = crate::ir::TypeExpr::new(&stripped);
        }
        return Some((
            "CastOpActionItem",
            Expr::at(ExprKind::Convert { value, ty }, line),
        ));
    }
    if let Some(v) = any.downcast_ref::<DefineLocalActionItem>() {
        return Some(("DefineLocalActionItem", convert_define_local(ctx, v, line)));
    }
    if let Some(v) = any.downcast_ref::<FunctionActionItem>() {
        return Some(("FunctionActionItem", convert_function(ctx, v, line)));
    }
    if let Some(v) = any.downcast_ref::<ClassActionItem>() {
        return Some(("ClassActionItem", convert_class(ctx, v, line)));
    }
    if let Some(v) = any.downcast_ref::<InterfaceActionItem>() {
        return Some(("InterfaceActionItem", convert_interface(ctx, v, line)));
    }
    if let Some(v) = any.downcast_ref::<StrictModeActionItem>() {
        return Some((
            "StrictModeActionItem",
            Expr::at(ExprKind::As2StrictMode { mode: v.mode }, line),
        ));
    }
    None
}
