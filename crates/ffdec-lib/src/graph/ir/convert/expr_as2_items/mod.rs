// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: AS2 command/value items (split from `expr_as2.rs`).

use std::rc::Rc;

use crate::graph::graph_target_item::GraphTargetItem;

use crate::flash::action::action::PROPERTY_NAMES;
use crate::flash::action::model::action_item::{is_empty_string, is_valid_name, print_identifier};
use crate::flash::action::model::as2_class_member_scope::As2ClassMemberScope;
use crate::flash::action::model::delete_action_item::DeleteActionItem;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::enumerate_action_item::EnumerateActionItem;
use crate::flash::action::model::enumerated_value_action_item::EnumeratedValueActionItem;
use crate::flash::action::model::fscommand_items::{FSCommand2ActionItem, FSCommandActionItem};
use crate::flash::action::model::get_property_action_item::GetPropertyActionItem;
use crate::flash::action::model::goto_frame2_action_item::GotoFrame2ActionItem;
use crate::flash::action::model::increment_action_item::{
    DecrementActionItem, IncrementActionItem,
};
use crate::flash::action::model::init_array_action_item::InitArrayActionItem;
use crate::flash::action::model::init_object_action_item::InitObjectActionItem;
use crate::flash::action::model::literal_commands::{
    EnumerationAssignmentValueActionItem, NextFrameActionItem, PlayActionItem, PrevFrameActionItem,
    StopActionItem, StopAllSoundsActionItem, StopDragActionItem, ToggleHighQualityActionItem,
};
use crate::flash::action::model::load_items::{
    GetURL2ActionItem, LoadMovieActionItem, LoadMovieNumActionItem, LoadVariablesActionItem,
    LoadVariablesNumActionItem,
};
use crate::flash::action::model::new_method_action_item::NewMethodActionItem;
use crate::flash::action::model::new_object_action_item::NewObjectActionItem;
use crate::flash::action::model::operand_items::{
    CallActionItem, EvalActionItem, RemoveSpriteActionItem, TraceActionItem,
};
use crate::flash::action::model::operations::pre_increment_action_item::{
    PreDecrementActionItem as As2PreDecrementActionItem,
    PreIncrementActionItem as As2PreIncrementActionItem,
};
use crate::flash::action::model::post_increment_action_item::{
    PostDecrementActionItem, PostIncrementActionItem,
};
use crate::flash::action::model::print_items::{
    CloneSpriteActionItem, PrintActionItem, PrintAsBitmapActionItem, PrintAsBitmapNumActionItem,
    PrintNumActionItem,
};
use crate::flash::action::model::profile::castlecrashers::ToBooleanActionItem;
use crate::flash::action::model::random_number_action_item::RandomNumberActionItem;
use crate::flash::action::model::set_property_action_item::SetPropertyActionItem;
use crate::flash::action::model::start_drag_action_item::StartDragActionItem;
use crate::flash::action::model::string_extract_action_item::{
    MBStringExtractActionItem, StringExtractActionItem,
};
use crate::flash::action::model::string_items::{
    GetURLActionItem, GotoFrameActionItem, GotoLabelActionItem, SetTargetActionItem,
};
use crate::flash::action::model::temporary_register::TemporaryRegister;
use crate::flash::action::model::timer_items::{GetTimeActionItem, GetVersionActionItem};
use crate::flash::action::model::type_of_action_item::{
    MBStringLengthActionItem, TypeOfActionItem,
};
use crate::flash::action::model::unary_action_items::{
    AsciiToCharActionItem, CharToAsciiActionItem, MBAsciiToCharActionItem, MBCharToAsciiActionItem,
    StringLengthActionItem, TargetPathActionItem, ToIntegerActionItem, ToNumberActionItem,
    ToStringActionItem,
};
use crate::flash::action::model::unload_items::{
    SetTarget2ActionItem, UnLoadMovieActionItem, UnLoadMovieNumActionItem,
};
use crate::flash::action::swf4::push::PushValue;
use crate::graph::ecma::to_number_as2;

use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::model::unary_op_item::UnaryOpItemBase;

use super::expr_as2::{call_name, direct_value_expr, int_expr, name_expr, str_expr};
use super::{ConvertCtx, convert_expr};
use crate::graph::ir::expr::{ExprKind, ObjectPair};
use crate::graph::ir::ops::UnOp;
use crate::graph::ir::{Expr, ExprRef};

type ConvResult = Option<(&'static str, ExprRef)>;

fn property_name(index: i32) -> &'static str {
    usize::try_from(index)
        .ok()
        .and_then(|i| PROPERTY_NAMES.get(i))
        .copied()
        .unwrap_or_default()
}

fn args(ctx: &mut ConvertCtx<'_>, items: &[ItemId]) -> Vec<ExprRef> {
    items.iter().map(|i| convert_expr(ctx, *i)).collect()
}

fn unary_call(ctx: &mut ConvertCtx<'_>, name: &str, value: ItemId, line: i32) -> ExprRef {
    call_name(name, vec![convert_expr(ctx, value)], line)
}

macro_rules! unary_as2 {
    ($ctx:expr, $item:expr, $any:expr, $ty:ty, $name:expr, $label:expr) => {
        if let Some(v) = $any.as_item::<$ty>() {
            return Some((
                $label,
                unary_call($ctx, $name, v.base().value_required(), $item.get_line()),
            ));
        }
    };
}

macro_rules! call_like_as2 {
    ($ctx:expr, $item:expr, $any:expr, $ty:ty, $name:expr, $label:expr) => {
        if let Some(v) = $any.as_item::<$ty>() {
            return Some((
                $label,
                unary_call($ctx, $name, v.base().value_required(), $item.get_line()),
            ));
        }
    };
}

macro_rules! literal_as2 {
    ($ctx:expr, $item:expr, $any:expr, $ty:ty, $name:expr, $label:expr) => {
        if $any.as_item::<$ty>().is_some() {
            return Some(($label, call_name($name, Vec::new(), $item.get_line())));
        }
    };
}

macro_rules! two_operand_as2 {
    ($ctx:expr, $item:expr, $any:expr, $ty:ty, $name:expr, $label:expr, $a:ident, $b:ident) => {
        if let Some(v) = $any.as_item::<$ty>() {
            return Some((
                $label,
                call_name(
                    $name,
                    vec![convert_expr($ctx, v.$a), convert_expr($ctx, v.$b)],
                    $item.get_line(),
                ),
            ));
        }
    };
}

mod init_and_call_items;
use crate::graph::item_arena::ItemId;
use crate::graph::unit_arena::must_rc;
use init_and_call_items::{
    convert_delete, convert_init_object, convert_new_method, convert_start_drag, load_like,
};
mod as2_family_b;
mod string_navigation_items;
mod unary_items;

pub(super) fn convert_family(ctx: &mut ConvertCtx<'_>, item_id: ItemId) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &*item_rc;
    let any = item;
    unary_as2!(
        ctx,
        item,
        any,
        ToNumberActionItem,
        "Number",
        "ToNumberActionItem"
    );
    unary_as2!(
        ctx,
        item,
        any,
        ToStringActionItem,
        "String",
        "ToStringActionItem"
    );
    unary_as2!(
        ctx,
        item,
        any,
        ToIntegerActionItem,
        "int",
        "ToIntegerActionItem"
    );
    unary_as2!(
        ctx,
        item,
        any,
        AsciiToCharActionItem,
        "chr",
        "AsciiToCharActionItem"
    );
    unary_as2!(
        ctx,
        item,
        any,
        CharToAsciiActionItem,
        "ord",
        "CharToAsciiActionItem"
    );
    unary_as2!(
        ctx,
        item,
        any,
        MBAsciiToCharActionItem,
        "mbchr",
        "MBAsciiToCharActionItem"
    );
    unary_as2!(
        ctx,
        item,
        any,
        MBCharToAsciiActionItem,
        "mbord",
        "MBCharToAsciiActionItem"
    );
    unary_as2!(
        ctx,
        item,
        any,
        StringLengthActionItem,
        "length",
        "StringLengthActionItem"
    );
    unary_as2!(
        ctx,
        item,
        any,
        TargetPathActionItem,
        "targetPath",
        "TargetPathActionItem"
    );
    unary_as2!(
        ctx,
        item,
        any,
        ToBooleanActionItem,
        "Boolean",
        "ToBooleanActionItem"
    );
    unary_as2!(
        ctx,
        item,
        any,
        RandomNumberActionItem,
        "random",
        "RandomNumberActionItem"
    );
    convert_integer_and_local_reg(ctx, item_id)
}

/// Family dispatch tail: temps, calls, literals.
pub(super) fn convert_integer_and_local_reg(
    ctx: &mut ConvertCtx<'_>,
    item_id: ItemId,
) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &*item_rc;
    let any = item;
    let line = item.get_line();
    if let Some(v) = any.as_item::<TemporaryRegister>() {
        return Some((
            "TemporaryRegister",
            convert_expr(ctx, v.base().value_required()),
        ));
    }
    call_like_as2!(ctx, item, any, EvalActionItem, "eval", "EvalActionItem");
    call_like_as2!(ctx, item, any, TraceActionItem, "trace", "TraceActionItem");
    call_like_as2!(ctx, item, any, CallActionItem, "call", "CallActionItem");
    call_like_as2!(
        ctx,
        item,
        any,
        RemoveSpriteActionItem,
        "removeMovieClip",
        "RemoveSpriteActionItem"
    );
    if any.as_item::<GetTimeActionItem>().is_some() {
        return Some(("GetTimeActionItem", call_name("getTimer", Vec::new(), line)));
    }
    if any.as_item::<GetVersionActionItem>().is_some() {
        return Some((
            "GetVersionActionItem",
            call_name("getVersion", Vec::new(), line),
        ));
    }
    literal_as2!(
        ctx,
        item,
        any,
        NextFrameActionItem,
        "nextFrame",
        "NextFrameActionItem"
    );
    literal_as2!(
        ctx,
        item,
        any,
        PrevFrameActionItem,
        "prevFrame",
        "PrevFrameActionItem"
    );
    literal_as2!(ctx, item, any, PlayActionItem, "play", "PlayActionItem");
    literal_as2!(ctx, item, any, StopActionItem, "stop", "StopActionItem");
    literal_as2!(
        ctx,
        item,
        any,
        StopAllSoundsActionItem,
        "stopAllSounds",
        "StopAllSoundsActionItem"
    );
    literal_as2!(
        ctx,
        item,
        any,
        ToggleHighQualityActionItem,
        "toggleHighQuality",
        "ToggleHighQualityActionItem"
    );
    literal_as2!(
        ctx,
        item,
        any,
        StopDragActionItem,
        "stopDrag",
        "StopDragActionItem"
    );
    string_navigation_items::convert_family_c(ctx, item_id)
}
