// SPDX-License-Identifier: LGPL-3.0-or-later
//! Castle Crashers profile actions (Java
//! `flash/action/profile/castlecrashers/*`): fused
//! push+operation actions read only when the Castle
//! Crashers `SwfProfile` is selected (see the
//! `profile` module doc for the reader seam).
//!
//! Documented deviations: `FlasmLexer` constructors
//! deferred with the pcode parser; byte
//! serialization (`getContentBytes`) deferred
//! port-wide (content lengths ported); a generic
//! Java-`null` value field (`readSingleValue` on an
//! unknown wire type) ports as `None` and becomes a
//! `PushValue::Undefined` when materialized as a
//! `DirectValueActionItem` (Java would carry the null
//! into the item); unknown name types in the stream
//! constructors panic with the Java
//! `IllegalArgumentException` message (Java throws
//! `IllegalArgumentException("Unknown name type: ")`
//! from the reader path).

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::action::action::Action;
use crate::flash::action::action_local_data::ActionLocalData;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
use crate::flash::action::model::timer_items::GetVersionActionItem;
use crate::flash::action::swf4::push::PushValue;
use crate::flash::base_local_data::BaseLocalData;
use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::translate_stack::TranslateStack;

pub mod push_define_local;
pub mod push_get_member;
pub mod push_get_variable;
pub mod push_get_variable2;
pub mod push_set_member;
pub mod to_boolean;

pub use push_define_local::ActionPushDefineLocal;
pub use push_get_member::ActionPushGetMember;
pub use push_get_variable::ActionPushGetVariable;
pub use push_get_variable2::ActionPushGetVariable2;
pub use push_set_member::ActionPushSetMember;
pub use to_boolean::ActionToBoolean;

/// Reads a name field (Java stream-constructor type
/// switch shared by PushGetVariable/PushDefineLocal):
/// type 0 = string, 8 = constant index (UI8), 9 =
/// constant index (UI16); anything else is a typed
/// stream error (was a panic).
pub(super) fn read_name(sis: &mut SwfInputStream<'_>) -> Result<PushValue, EndOfStreamException> {
    let value_type = sis.read_ui8()?;
    match value_type {
        0 => Ok(PushValue::Str(sis.read_string()?)),
        8 => Ok(PushValue::Constant(
            crate::flash::action::swf4::push::ConstantIndex::new(sis.read_ui8()?),
        )),
        9 => Ok(PushValue::Constant(
            crate::flash::action::swf4::push::ConstantIndex::new(sis.read_ui16()?),
        )),
        _ => Err(EndOfStreamException {
            message: format!("Unknown name type: {value_type}"),
        }),
    }
}

/// Reads one generic value (Java
/// `ActionPush.readSingleValue`; unknown wire types
/// yield `None`, Java's `null`).
pub(super) fn read_value(
    sis: &mut SwfInputStream<'_>,
) -> Result<Option<PushValue>, EndOfStreamException> {
    crate::flash::action::swf4::push::ActionPush::read_single_value(sis)
}

/// Content length of an optional value (Java
/// `ActionPush.getValueContentBytesLength`; `None`
/// falls through to 0).
pub(super) fn value_content_length(value: Option<&PushValue>) -> i32 {
    value.map_or(0, PushValue::content_bytes_length)
}

/// String form of a name field (Java `toString` name
/// part: `ConstantIndex.toString(pool, resolveConstants)`
/// or a quoted escaped string; `resolveConstants`
/// defaults true upstream — verified
/// `@ConfigurationDefaultBoolean(true)` — so pool
/// strings resolve when a pool is present).
pub(super) fn name_to_string(name: &PushValue, pool: Option<&[String]>) -> String {
    match name {
        PushValue::Constant(index) => pool
            .and_then(|pool| usize::try_from(index.index).ok().and_then(|i| pool.get(i)))
            .map_or_else(
                || format!("constant{}", index.index),
                |text| format!("\"{}\"", escape_action_script_string(text)),
            ),
        PushValue::Str(text) => format!("\"{}\"", escape_action_script_string(text)),
        _ => String::new(),
    }
}

/// String form of a generic value (Java static
/// `ActionPush.valueToString`); `None` (Java `null`,
/// on which Java would NPE) renders `"null"`.
pub(super) fn value_to_string(value: Option<&PushValue>, pool: Option<&[String]>) -> String {
    match value {
        Some(value @ (PushValue::Constant(_) | PushValue::Str(_))) => name_to_string(value, pool),
        Some(PushValue::Register(register)) => format!("register{}", register.number),
        Some(PushValue::Float(number)) => {
            format!(
                "{}f",
                EcmaValue::Number(f64::from(*number)).to_string_value()
            )
        }
        Some(PushValue::Double(number)) => {
            let text = EcmaValue::Number(*number).to_string_value();
            if !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) {
                format!("{text}.0")
            } else {
                text
            }
        }
        Some(PushValue::Bool(flag)) => flag.to_string(),
        Some(PushValue::Int(number)) => number.to_string(),
        Some(PushValue::Null) | None => "null".to_string(),
        Some(PushValue::Undefined) => "undefined".to_string(),
    }
}

/// Builds a `DirectValueActionItem` from a value field
/// (Java `new DirectValueActionItem(this, lineStart,
/// 0, value, constantPool)`; `None` becomes the
/// undefined push value, documented above).
pub(super) fn direct_value(
    src: Option<&crate::graph::item_arena::SourceId>,
    line: Option<&crate::graph::item_arena::SourceId>,
    value: Option<&PushValue>,
    pool: Option<&[String]>,
) -> DirectValueActionItem {
    DirectValueActionItem::new(
        src.copied(),
        line.copied(),
        0,
        value.cloned().unwrap_or(PushValue::Undefined),
        pool.map_or_else(std::rc::Rc::default, std::rc::Rc::from),
    )
}

/// Looks up a computed variable value (Java
/// `variables.get(nameStr)` over the `ActionLocalData`
/// registry cell).
pub(super) fn variables_get(
    local_data: &mut dyn BaseLocalData,
    name: &str,
) -> Option<Box<dyn GraphTargetItem>> {
    let ld = local_data.as_any_mut().downcast_mut::<ActionLocalData>()?;
    ld.variables.borrow().get(name).map(|item| item.clone_box())
}

/// Shared PushGetVariable-family tail (Java
/// `ActionPushGetVariable.translate` /
/// `ActionPushGetVariable2.translate` after the name
/// item is built): `/:$version` pushes a
/// `GetVersionActionItem`, otherwise a
/// `GetVariableActionItem` carrying the computed
/// value cache (no simple-flag marking in the Java
/// profile actions).
pub(super) fn translate_get_variable_named(
    src: Option<&crate::graph::item_arena::SourceId>,
    line: Option<&crate::graph::item_arena::SourceId>,
    name_item: &DirectValueActionItem,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
) {
    let name_str = name_item.to_string_no_quotes(&LocalData::empty());
    let computed = variables_get(local_data, &name_str);
    if matches!(&name_item.value, PushValue::Str(text) if text == "/:$version") {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            GetVersionActionItem::new(src.copied(), line.copied()),
        )));
    } else {
        let mut item = GetVariableActionItem::new(
            src.copied(),
            line.copied(),
            crate::graph::item_arena::alloc_current(Box::new(name_item.clone())),
        );
        item.set_computed_value(computed.map(crate::graph::item_arena::alloc_current));
        stack.push(crate::graph::item_arena::alloc_current(Box::new(item)));
    }
}

/// Executes a synthetic `ActionPush` then a follow-up
/// fused action (Java `push.execute(lda); return
/// fused.execute(lda)` composition shared by the
/// castlecrashers push actions).
pub(super) fn execute_push_then(
    values: Vec<PushValue>,
    pool: Option<&[String]>,
    charset: &str,
    lda: &mut crate::flash::action::local_data_area::LocalDataArea,
    fused: &dyn Action,
) -> bool {
    let content_length = values.iter().map(PushValue::content_bytes_length).sum();
    let push = crate::flash::action::swf4::push::ActionPush {
        base: crate::flash::action::action_base::ActionBase::new(0x96, content_length, charset),
        values: std::rc::Rc::from(values),
        replacement: None,
        constant_pool: pool.map(|pool| std::rc::Rc::from(pool.to_vec())),
    };
    let _ = push.action_execute(lda);
    fused.action_execute(lda)
}
