// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/as2/ActionScript2ClassDetector.java`:
//! detects AS2 classes inside DoInitAction scripts by
//! recognizing the compiler's class-construction command
//! sequences and folding them into `ClassActionItem` /
//! `InterfaceActionItem` nodes.
//!
//! Split: `path` (member-path helpers + ternar expansion),
//! `initializer` (sequenced static initializers),
//! `content` (class-content prologue + assembly),
//! `member_loop` (trait collection loop), `add_property`
//! (its `addProperty` branch), `variants` (the two
//! `checkIfVariants` shapes).
//!
//! Documented deviations (port-wide clone rules):
//! - Java mutates the shared item objects in place; the port
//!   works on owned clones (`clone_box`), so mutations land
//!   on the clones that end up in the detected class items
//!   (the input `commands` range is replaced by the class
//!   item, as upstream).
//! - The `variables` map and the collected-but-unused
//!   `__register` pattern / defined-registers set of the
//!   Java body have no observable effect and are not
//!   modeled (the parameter is kept for signature parity).
//! - The WARNING log on detection failure is dropped (no
//!   logger port); detection failure is a silent `false`.
//! - Identity comparisons against other list entries
//!   (`member.value != saved.value`) port as structural
//!   `value_equals` (see `initializer`).

/// `addProperty` handling of the trait loop.
pub mod add_property;
pub mod content;
pub mod initializer;
pub mod member_loop;
pub mod path;
pub mod variants;

use std::collections::HashMap;

use crate::flash::action::action_local_data::UninitializedClassTraits;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::swf4::push::PushValue;
use crate::graph::block::block_subs_mut;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::script_end_item::ScriptEndItem;

use crate::flash::action::model::exit_items::ReturnActionItem;

/// Detection assertion failure (Java inner
/// `AssertException`).
#[derive(Debug, Clone)]
pub struct AssertException {
    condition: String,
}

impl AssertException {
    /// Constructs the failure (Java constructor).
    #[must_use]
    pub fn new(condition: &str) -> Self {
        Self {
            condition: condition.to_string(),
        }
    }

    /// Failure condition text (Java `getCondition`).
    #[must_use]
    pub fn get_condition(&self) -> &str {
        &self.condition
    }
}

impl std::fmt::Display for AssertException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.condition)
    }
}

impl std::error::Error for AssertException {}

/// Result alias for detector helpers (Java
/// `throws AssertException`).
pub type DetectorResult<T> = Result<T, AssertException>;

/// AS2 class detector entry point (Java
/// `ActionScript2ClassDetector`).
pub struct ActionScript2ClassDetector;

impl ActionScript2ClassDetector {
    /// Checks a command list for AS2 classes (Java
    /// `checkClass`): works on a local copy and replaces
    /// `commands` only when something was detected.
    pub fn check_class(
        uninitialized_class_traits: &UninitializedClassTraits,
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        variables: &HashMap<String, Box<dyn GraphTargetItem>>,
        script_path: &str,
    ) {
        let mut local_commands: Vec<Box<dyn GraphTargetItem>> =
            commands.iter().map(|item| item.clone_box()).collect();
        let mut changed = false;
        for pos in 0..local_commands.len() {
            if variants::check_if_variants(
                uninitialized_class_traits,
                &mut local_commands,
                variables,
                pos,
                script_path,
            ) {
                changed = true;
            }
        }
        if changed {
            *commands = local_commands;
        }
    }
}

/// Java simple class name for assertion messages
/// (`item.getClass().getSimpleName()`); covers the item
/// types reachable in detector messages, falling back to
/// the trait name for the rest.
#[allow(
    clippy::cognitive_complexity,
    reason = "flat TypeId match chain (Java getSimpleName)"
)]
pub(crate) fn simple_class_name(item: &dyn GraphTargetItem) -> &'static str {
    use std::any::TypeId;

    use crate::flash::action::model::call_function_action_item::CallFunctionActionItem;
    use crate::flash::action::model::call_method_action_item::CallMethodActionItem;
    use crate::flash::action::model::define_local_action_item::DefineLocalActionItem;
    use crate::flash::action::model::extends_implements_items::{
        ExtendsActionItem, ImplementsOpActionItem,
    };
    use crate::flash::action::model::function_action_item::FunctionActionItem;
    use crate::flash::action::model::get_member_action_item::GetMemberActionItem;
    use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
    use crate::flash::action::model::new_method_action_item::NewMethodActionItem;
    use crate::flash::action::model::new_object_action_item::NewObjectActionItem;
    use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
    use crate::flash::action::model::set_variable_action_item::SetVariableActionItem;
    use crate::flash::action::model::store_register_action_item::StoreRegisterActionItem;
    use crate::flash::action::model::temporary_register::TemporaryRegister;
    use crate::flash::action::model::temporary_register_mark::TemporaryRegisterMark;
    use crate::graph::model::comma_expression_item::CommaExpressionItem;
    use crate::graph::model::if_item::IfItem;
    use crate::graph::model::not_item::NotItem;
    use crate::graph::model::pop_item::PopItem;
    use crate::graph::model::set_temporary_item::SetTemporaryItem;
    use crate::graph::model::temporary_item::TemporaryItem;
    use crate::graph::model::ternar_op_item::TernarOpItem;

    let type_id = item.as_any().type_id();
    let mut name: Option<&'static str> = None;
    macro_rules! check {
        ($t:ty, $n:literal) => {
            if type_id == TypeId::of::<$t>() {
                name = Some($n);
            }
        };
    }
    check!(CallFunctionActionItem, "CallFunctionActionItem");
    check!(CallMethodActionItem, "CallMethodActionItem");
    check!(DefineLocalActionItem, "DefineLocalActionItem");
    check!(DirectValueActionItem, "DirectValueActionItem");
    check!(ExtendsActionItem, "ExtendsActionItem");
    check!(FunctionActionItem, "FunctionActionItem");
    check!(GetMemberActionItem, "GetMemberActionItem");
    check!(GetVariableActionItem, "GetVariableActionItem");
    check!(ImplementsOpActionItem, "ImplementsOpActionItem");
    check!(NewMethodActionItem, "NewMethodActionItem");
    check!(NewObjectActionItem, "NewObjectActionItem");
    check!(ReturnActionItem, "ReturnActionItem");
    check!(ScriptEndItem, "ScriptEndItem");
    check!(SetMemberActionItem, "SetMemberActionItem");
    check!(SetVariableActionItem, "SetVariableActionItem");
    check!(SetTemporaryItem, "SetTemporaryItem");
    check!(StoreRegisterActionItem, "StoreRegisterActionItem");
    check!(TemporaryItem, "TemporaryItem");
    check!(TemporaryRegister, "TemporaryRegister");
    check!(TemporaryRegisterMark, "TemporaryRegisterMark");
    check!(CommaExpressionItem, "CommaExpressionItem");
    check!(IfItem, "IfItem");
    check!(NotItem, "NotItem");
    check!(PopItem, "PopItem");
    check!(PushItem, "PushItem");
    check!(TernarOpItem, "TernarOpItem");
    name.unwrap_or("GraphTargetItem")
}

/// Nulls out `ReturnActionItem` values that are the
/// `undefined` literal, recursively (Java visitor in the
/// setter cleanup and the constructor finalization).
pub(crate) fn null_undefined_returns(items: &mut [Box<dyn GraphTargetItem>]) {
    for item in items {
        null_undefined_returns_in_item(item);
    }
}

fn null_undefined_returns_in_item(item: &mut Box<dyn GraphTargetItem>) {
    if let Some(ret) = item.as_any_mut().downcast_mut::<ReturnActionItem>()
        && let Some(value) = ret.value()
        && let Some(dv) = value.as_any().downcast_ref::<DirectValueActionItem>()
        && matches!(dv.value, PushValue::Undefined)
    {
        ret.base_mut().value = None;
    }
    if let Some(subs) = block_subs_mut(item) {
        for sub in subs {
            null_undefined_returns(sub);
        }
    }
}

/// `visitRecursively` form of the return cleanup: the
/// action items themselves are not offered to the visitor
/// (Java setter/constructor loops), only their descendants
/// (via block sublists; returns nested in non-block
/// operands cannot occur for statements).
pub(crate) fn null_undefined_returns_descendants(items: &mut [Box<dyn GraphTargetItem>]) {
    for item in items {
        if let Some(subs) = block_subs_mut(item) {
            for sub in subs {
                null_undefined_returns(sub);
            }
        }
    }
}
