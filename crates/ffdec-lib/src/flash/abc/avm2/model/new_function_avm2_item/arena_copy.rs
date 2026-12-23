// SPDX-License-Identifier: LGPL-3.0-or-later
//! Generated `arena_copy` / `arena_copy_mapped` impls
//! (split for the layout limit).

use super::NewFunctionAvm2Item;
use crate::graph::item_arena::ItemArena;

impl NewFunctionAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            function_name: self.function_name.clone(),
            path: self.path.clone(),
            is_static: self.is_static,
            script_index: self.script_index,
            class_index: self.class_index,
            abc: self.abc.clone(),
            method_index: self.method_index,
            scope_stack: self.scope_stack.clone(),
        }
    }
}

impl NewFunctionAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            function_name: self.function_name.clone(),
            path: self.path.clone(),
            is_static: self.is_static,
            script_index: self.script_index,
            class_index: self.class_index,
            abc: self.abc.clone(),
            method_index: self.method_index,
            scope_stack: self.scope_stack.clone(),
        }
    }
}
