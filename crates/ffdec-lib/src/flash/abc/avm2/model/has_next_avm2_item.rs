//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.HasNextAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};

/// Has-next item (Java `HasNextAVM2Item`).
#[derive(Debug)]
pub struct HasNextAvm2Item {
    avm2: Avm2ItemBase,
    /// Index (Java `index`; nullable in Java).
    pub index: Option<crate::graph::item_arena::ItemId>,
    /// Object (Java `obj`; nullable in Java).
    pub obj: Option<crate::graph::item_arena::ItemId>,
}

impl HasNextAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            index: self.index.map(|id| arena.copy_subtree(id)),
            obj: self.obj.map(|id| arena.copy_subtree(id)),
        }
    }
}

impl HasNextAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            index: self.index,
            obj: self.obj,
        }
    }
}

impl HasNextAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        index: Option<crate::graph::item_arena::ItemId>,
        obj: Option<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(
                instruction,
                line_start_ins,
                crate::graph::graph_target_item::NOPRECEDENCE,
            ),
            index,
            obj,
        }
    }

    /// Java `hashCode()` (`29`-based over index, object).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 29 * 5
            + super::avm2_item::objects_hash_code(
                self.index
                    .and_then(crate::graph::item_arena::item_rc)
                    .as_ref()
                    .map(|rc| &***rc),
            );
        hash = 29 * hash
            + super::avm2_item::objects_hash_code(
                self.obj
                    .and_then(crate::graph::item_arena::item_rc)
                    .as_ref()
                    .map(|rc| &***rc),
            );
        hash
    }
}

impl GraphTargetItem for HasNextAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(index) = self.index {
            visitor.visit(index);
        }
        if let Some(obj) = self.obj {
            visitor.visit(obj);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let obj_toks: String = if let Some(obj) = &self.obj {
            crate::graph::item_arena::with_item(*obj, |item| {
                item.tokens_try_with(*obj, local_data, "", false)
            })
            .unwrap_or_default()
            .render_as3()
        } else {
            "null".to_string()
        };
        let index_toks: String = if let Some(index) = &self.index {
            crate::graph::item_arena::with_item(*index, |item| {
                item.tokens_try_with(*index, local_data, "", false)
            })
            .unwrap_or_default()
            .render_as3()
        } else {
            "null".to_string()
        };
        ItemTokens::literal_as3(&format!("§§hasnext({obj_toks},{index_toks})"))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::boolean()))
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<HasNextAvm2Item>()
            .is_some_and(|other_item| {
                fn opt_eq(
                    a: Option<crate::graph::item_arena::ItemId>,
                    b: Option<crate::graph::item_arena::ItemId>,
                ) -> bool {
                    match (a, b) {
                        (None, None) => true,
                        (Some(x), Some(y)) => {
                            crate::graph::graph_target_item::objects_value_equals(x, y)
                        }
                        _ => false,
                    }
                }
                opt_eq(self.index, other_item.index) && opt_eq(self.obj, other_item.obj)
            })
    }

    fn arena_deep_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for HasNextAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for HasNextAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
