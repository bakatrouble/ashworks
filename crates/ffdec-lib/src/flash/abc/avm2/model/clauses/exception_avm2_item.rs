// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.clauses.ExceptionAVM2Item`
//! plus `ABCException.getVarName`/`getTypeName` from
//! `flash/abc/types/ABCException` (FFDec `ABCException`
//! maps to the in-tree `ash_abc_core::structured::Exception`;
//! pool indices become `type_name`/`variable_name`).
//! `toSource` has no Java counterpart here.

use crate::graph::graph_target_item::{NOPRECEDENCE, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use crate::flash::abc::avm2::model::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;

/// Default catch-variable name (Java
/// `ABCException.DEFAULT_EXCEPTION_NAME`).
pub const DEFAULT_EXCEPTION_NAME: &str = "_loc_e_";

/// Catch variable name (Java
/// `ABCException.getVarName`); a missing pool yields the
/// default name instead of Java's NPE.
#[must_use]
pub fn exception_var_name(
    exception: &ash_abc_core::structured::Exception,
    shared: &SharedContext,
    state: &RenderState,
) -> String {
    if exception.variable_name == 0 {
        return DEFAULT_EXCEPTION_NAME.to_string();
    }
    let Some(constants) = shared.constants_avm2.as_deref() else {
        return DEFAULT_EXCEPTION_NAME.to_string();
    };
    // Java passes null fullyQualifiedNames for var names.
    constants.multiname_get_name(
        exception.variable_name.cast_signed(),
        &state.used_deobfuscations,
        &[],
        false,
        true,
    )
}

/// Catch type name (Java `ABCException.getTypeName`); a
/// missing pool yields `*` instead of Java's NPE.
#[must_use]
pub fn exception_type_name(
    exception: &ash_abc_core::structured::Exception,
    shared: &SharedContext,
    state: &RenderState,
) -> String {
    if exception.type_name == 0 {
        return "*".to_string();
    }
    let Some(constants) = shared.constants_avm2.as_deref() else {
        return "*".to_string();
    };
    constants.multiname_get_name(
        exception.type_name.cast_signed(),
        &state.used_deobfuscations,
        &state.fully_qualified_names,
        false,
        true,
    )
}

/// Exception item (Java `ExceptionAVM2Item`).
#[derive(Debug)]
pub struct ExceptionAvm2Item {
    avm2: Avm2ItemBase,
    /// Exception (Java `exception`).
    pub exception: ash_abc_core::structured::Exception,
    /// Catch-all flag (Java `catchAll`).
    pub catch_all: bool,
}

impl ExceptionAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            exception: self.exception.clone(),
            catch_all: self.catch_all,
        }
    }
}

impl ExceptionAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            exception: self.exception.clone(),
            catch_all: self.catch_all,
        }
    }
}

impl ExceptionAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(exception: ash_abc_core::structured::Exception) -> Self {
        Self {
            avm2: Avm2ItemBase::new(None, None, NOPRECEDENCE),
            exception,
            catch_all: false,
        }
    }
}

impl ExceptionAvm2Item {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let name = exception_var_name(&self.exception, shared, state);
        ItemTokens::as3_expr(ItemTokens::as3_parsed(&name))
    }

    pub(crate) fn has_return_value() -> bool {
        false
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<ExceptionAvm2Item>()
            .is_some_and(|other_item| {
                other_item.exception == self.exception && other_item.catch_all == self.catch_all
            })
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for ExceptionAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for ExceptionAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
