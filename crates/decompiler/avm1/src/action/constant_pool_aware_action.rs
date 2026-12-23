// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/ConstantPoolAwareAction.java`:
//! actions that carry the SWF5+ constant pool in effect
//! at their position (the reader's `fixConstantPools`
//! stamps them).

use std::any::{Any, TypeId};

use super::profile::castlecrashers::{
    ActionPushDefineLocal, ActionPushGetMember, ActionPushGetVariable, ActionPushGetVariable2,
    ActionPushSetMember,
};
use super::swf4::push::ActionPush;

/// Constant-pool aware action (Java
/// `ConstantPoolAwareAction` interface).
pub trait ConstantPoolAwareAction {
    /// Sets the constant pool (Java `setConstantPool`).
    fn set_constant_pool(&mut self, constant_pool: Vec<String>);

    /// Current constant pool (Java `getConstantPool`;
    /// `None` until stamped upstream).
    fn get_constant_pool(&self) -> Option<&[String]>;
}

impl ConstantPoolAwareAction for ActionPush {
    fn set_constant_pool(&mut self, constant_pool: Vec<String>) {
        self.constant_pool = Some(std::rc::Rc::from(constant_pool));
    }

    fn get_constant_pool(&self) -> Option<&[String]> {
        self.constant_pool.as_deref()
    }
}

/// Whether the item is constant-pool aware (Java
/// `instanceof ConstantPoolAwareAction`; port registry:
/// `ActionPush` plus the castlecrashers profile push
/// actions, 6e-83).
#[must_use]
pub fn is_constant_pool_aware(item: &dyn Any) -> bool {
    let type_id = item.type_id();
    type_id == TypeId::of::<ActionPush>()
        || type_id == TypeId::of::<ActionPushGetVariable>()
        || type_id == TypeId::of::<ActionPushGetVariable2>()
        || type_id == TypeId::of::<ActionPushGetMember>()
        || type_id == TypeId::of::<ActionPushSetMember>()
        || type_id == TypeId::of::<ActionPushDefineLocal>()
}
