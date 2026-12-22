//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.FindDefAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};

/// Find-definition item (Java `FindDefAVM2Item`).
#[derive(Debug)]
pub struct FindDefAvm2Item {
    avm2: Avm2ItemBase,
    /// Property multiname pool index (Java `propertyName`
    /// `Multiname` field, held as its pool index).
    pub property_name_index: i32,
}

impl FindDefAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            property_name_index: self.property_name_index,
        }
    }
}

impl FindDefAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            property_name_index: self.property_name_index,
        }
    }
}

impl FindDefAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        property_name_index: i32,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(
                instruction,
                line_start_ins,
                crate::graph::graph_target_item::PRECEDENCE_PRIMARY,
            ),
            property_name_index,
        }
    }

    /// Java `hashCode()` (`83`-based; the child hash is
    /// the pool index stand-in).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        83 * 5 + self.property_name_index
    }
}

impl GraphTargetItem for FindDefAvm2Item {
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
        // Java FindDefAVM2Item.appendTo: namespace name
        // chain printed printable. Documented deviation
        // (6e-95): the port LocalData carries no SWF
        // reference, so toPrintableString receives None;
        // the used-deobfuscations set is cloned because
        // appendTo takes &LocalData (tracking writes are
        // discarded, reads observe existing entries).
        let text: String = (if let Some(constants) = local_data.constants_avm2.as_deref()
            && let Some((_, name_index)) = constants.multiname_namespace(self.property_name_index)
            && name_index != 0
        {
            let chain = crate::graph::dotted_chain::DottedChain::parse_no_suffix(Some(
                &constants.get_string(name_index),
            ));
            let mut used = local_data.used_deobfuscations.clone();
            Some(chain.to_printable_string(&mut used, None, true))
        } else {
            None
        })
        .unwrap_or_default();
        if text.is_empty() {
            ItemTokens::empty(true)
        } else {
            ItemTokens::literal_as3(&text)
        }
    }

    fn has_return_value(&self) -> bool {
        true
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
            .downcast_ref::<FindDefAvm2Item>()
            .is_some_and(|other_item| other_item.property_name_index == self.property_name_index)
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

impl Avm2Item for FindDefAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for FindDefAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
