// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.ParenthesisItem`.

use std::any::Any;
use std::rc::Rc;

use crate::flash::source_generator_local_data::SourceGeneratorLocalData;
use crate::graph::compilation_exception::CompilationException;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::item_rc;
use crate::graph::item_arena::with_item;
use crate::graph::simple_value::SimpleValue;
use crate::graph::source_generator::SourceGenerator;

/// Parenthesis item (Java `ParenthesisItem`); the wrapped value
/// lives in `TargetBase.value` (Java `super(..., value)`).
#[derive(Debug)]
pub struct ParenthesisItem {
    base: TargetBase,
}

impl ParenthesisItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
        }
    }
}

impl ParenthesisItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
        }
    }
}

impl ParenthesisItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        value: ItemId,
    ) -> Self {
        Self {
            base: TargetBase::new(
                dialect,
                src,
                line_start_ins,
                PRECEDENCE_PRIMARY,
                Some(value),
            ),
        }
    }

    /// The wrapped value (Java `value` field).
    #[must_use]
    pub fn value(&self) -> Option<ItemId> {
        self.base.value
    }
}

impl SimpleValue for ParenthesisItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl ParenthesisItem {}

impl GraphTargetItem for ParenthesisItem {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&self, self_id: ItemId) -> Option<ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn to_source(
        &self,
        local_data: &mut SourceGeneratorLocalData,
        generator: &mut dyn SourceGenerator,
    ) -> Result<Vec<SourceId>, CompilationException> {
        // Java: return value.toSource(localData, generator).
        match self.base.value.and_then(item_rc) {
            Some(value) => value.to_source(local_data, generator),
            None => Ok(Vec::new()),
        }
    }

    fn has_return_value(&self) -> bool {
        self.base.value.is_some_and(|__value_id| {
            with_item(__value_id, |value| value.has_return_value()).unwrap_or(false)
        })
    }

    fn return_type(&self, self_id: ItemId) -> ItemId {
        // Java: return value.returnType().
        match self.base.value {
            Some(value_id) => {
                with_item(value_id, |value| value.return_type(value_id)).unwrap_or(self_id)
            }
            None => self_id,
        }
    }

    // Java equals/hashCode are not overridden (identity).

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}
