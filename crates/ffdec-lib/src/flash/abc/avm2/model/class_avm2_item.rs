//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.ClassAVM2Item`
//! (`toSource` has no Java counterpart here; Java
//! `getResultAsBoolean() == true` override landed
//! with the trait hook in 6e-104.)

use std::any::Any;

use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};

/// Class item (Java `ClassAVM2Item`).
#[derive(Debug)]
pub struct ClassAvm2Item {
    avm2: Avm2ItemBase,
    /// Class multiname pool index (Java `className`
    /// `Multiname` field, held as its pool index).
    pub class_name_index: Option<i32>,
    /// Class name chain (Java `classNameAsStr`).
    pub class_name_as_str: Option<crate::graph::dotted_chain::DottedChain>,
}

impl ClassAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            class_name_index: self.class_name_index,
            class_name_as_str: self.class_name_as_str.clone(),
        }
    }
}

impl ClassAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            class_name_index: self.class_name_index,
            class_name_as_str: self.class_name_as_str.clone(),
        }
    }
}

impl ClassAvm2Item {
    /// Constructs the item from a multiname pool index
    /// (Java `ClassAVM2Item(Multiname)` constructor).
    #[must_use]
    pub fn new_with_multiname_index(class_name_index: i32) -> Self {
        Self {
            avm2: Avm2ItemBase::new(
                None,
                None,
                crate::graph::graph_target_item::PRECEDENCE_PRIMARY,
            ),
            class_name_index: Some(class_name_index),
            class_name_as_str: None,
        }
    }

    /// Constructs the item from a name chain (Java
    /// `ClassAVM2Item(DottedChain)` constructor).
    #[must_use]
    pub fn new_with_name(class_name_as_str: crate::graph::dotted_chain::DottedChain) -> Self {
        Self {
            avm2: Avm2ItemBase::new(
                None,
                None,
                crate::graph::graph_target_item::PRECEDENCE_PRIMARY,
            ),
            class_name_index: None,
            class_name_as_str: Some(class_name_as_str),
        }
    }
}

impl GraphTargetItem for ClassAvm2Item {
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

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        if let Some(chain) = &self.class_name_as_str {
            // Java ClassAVM2Item.appendTo
            // (ClassAVM2Item.java:70): fqn → printable
            // chain, else printable last segment.
            let mut used = local_data.used_deobfuscations.clone();
            let printed = if local_data.fully_qualified_names.contains(chain) {
                chain.to_printable_string(&mut used, None, true)
            } else {
                crate::flash::identifiers_deobfuscation::print::print_identifier(
                    None,
                    &mut used,
                    true,
                    chain.get_last(),
                    &[],
                )
            };
            return ItemTokens::literal_as3(&printed);
        }
        let name_toks: String = (if let Some(index) = self.class_name_index
            && let Some(constants) = local_data.constants_avm2.as_deref()
        {
            let name = constants.multiname_get_name(
                index,
                &local_data.used_deobfuscations,
                &local_data.fully_qualified_names,
                false,
                true,
            );
            Some(ItemTokens::literal_as3(&name).render_as3())
        } else {
            None
        })
        .unwrap_or_default();
        ItemTokens::literal_as3(&name_toks)
    }

    fn get_result_as_boolean(&self) -> bool {
        // Java ClassAVM2Item.getResultAsBoolean (:86-88).
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<ClassAvm2Item>()
            .is_some_and(|other_item| {
                other_item.class_name_index == self.class_name_index
                    && other_item.class_name_as_str == self.class_name_as_str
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

impl Avm2Item for ClassAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for ClassAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
