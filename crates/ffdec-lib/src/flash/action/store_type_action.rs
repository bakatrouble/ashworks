// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/StoreTypeAction.java`: the
//! store-type action interface (variable-name
//! resolution over the translation stack/pool).
//!
//! Upstream the interface has no consumers beyond its
//! two implementors (`ActionSetVariable`,
//! `ActionStoreRegister`) — verified by repository-wide
//! search — so it is ported as a faithful seam with
//! registry predicate, like the other marker traits.
//!
//! Documented deviations: the `SWF` parameter ports
//! as `Option<&Swf>` (the port stack carries no live
//! SWF in this layer) and the AS2 `LocalData.create(cpool,
//! swf, usedDeobfuscations)` seeding reduces to the
//! `used_deobfuscations` set, because the port
//! `LocalData` has no AS2 constant-pool/SWF fields
//! (6e-45 drops) and `DirectValueActionItem` resolves
//! constants from its own pool snapshot.

use std::any::{Any, TypeId};
use std::collections::HashSet;

use crate::flash::action::model::action_item::to_string_no_quotes;
use crate::flash::action::model::constant_pool::ConstantPool;
use crate::flash::action::swf4::ActionSetVariable;
use crate::flash::action::swf5::ActionStoreRegister;
use crate::flash::swf::container::Swf;
use crate::graph::model::local_data::LocalDataParts;
use crate::graph::translate_stack::TranslateStack;

/// Store-type action interface (Java
/// `StoreTypeAction`).
pub trait StoreTypeAction {
    /// Variable name for the stored value (Java
    /// `getVariableName`); `None` = Java `null`.
    fn get_variable_name(
        &self,
        used_deobfuscations: &HashSet<String>,
        stack: &TranslateStack,
        cpool: &ConstantPool,
        swf: Option<&Swf>,
    ) -> Option<String>;
}

impl StoreTypeAction for ActionSetVariable {
    fn get_variable_name(
        &self,
        used_deobfuscations: &HashSet<String>,
        stack: &TranslateStack,
        _cpool: &ConstantPool,
        _swf: Option<&Swf>,
    ) -> Option<String> {
        if stack.size() < 2 {
            return None;
        }
        let mut local_data = LocalDataParts::empty();
        local_data
            .state
            .used_deobfuscations
            .clone_from(used_deobfuscations);
        // Java: stack.get(size - 2).toStringNoQuotes(...)
        // (second-from-top = the name operand).
        let item = stack.peek_from_top_ref_rc(2)?;
        Some(to_string_no_quotes(
            &item,
            &local_data.shared,
            &local_data.state,
        ))
    }
}

impl StoreTypeAction for ActionStoreRegister {
    fn get_variable_name(
        &self,
        _used_deobfuscations: &HashSet<String>,
        _stack: &TranslateStack,
        _cpool: &ConstantPool,
        _swf: Option<&Swf>,
    ) -> Option<String> {
        Some(format!("__register{}", self.register_number))
    }
}

/// Whether the item is a store-type action (Java
/// `instanceof StoreTypeAction`; port registry).
#[must_use]
pub fn is_store_type_action(item: &dyn Any) -> bool {
    let type_id = item.type_id();
    type_id == TypeId::of::<ActionSetVariable>() || type_id == TypeId::of::<ActionStoreRegister>()
}
