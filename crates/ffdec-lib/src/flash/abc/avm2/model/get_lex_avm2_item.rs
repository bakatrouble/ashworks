// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.GetLexAVM2Item`.
//!
//! Mapping: Java `propertyName` holds an FFDec
//! `Multiname` object; the port stores its pool index
//! (`multiname_index`) and resolves names through the
//! constant-pool adapter. `fullPropertyName` is
//! computed in the constructor (`getNameWithNamespace`)
//! as in Java. Stand-ins (see `avm2_constant_pool`):
//! the lexical-package lookup and property ambiguity
//! run when the caller sets `LocalData.abc_index`
//! (Java NPEs on a null index with a class set; the
//! port stays `None`); src-data `localName`
//! assignments are not ported (same as
//! `LocalRegAVM2Item`); a missing `constantsAvm2` in
//! `LocalData` (Java NPE) falls back to the raw full
//! property name.

use std::any::Any;
use std::collections::HashSet;
use std::rc::Rc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::format_property::get_lexical_package_property_name;
use super::avm2_item::{Avm2Item, Avm2ItemBase};

/// Get-lexical item (Java `GetLexAVM2Item`).
#[derive(Debug)]
pub struct GetLexAvm2Item {
    avm2: Avm2ItemBase,
    /// Multiname pool index (Java `propertyName`).
    pub multiname_index: i32,
    /// Declared type (Java `type`).
    pub type_item: Option<crate::graph::item_arena::ItemId>,
    /// Call type (Java `callType`).
    pub call_type: Option<crate::graph::item_arena::ItemId>,
    /// Static flag (Java `isStatic`).
    pub is_static: bool,
    full_property_name: DottedChain,
}

impl GetLexAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            multiname_index: self.multiname_index,
            type_item: self.type_item.map(|id| arena.copy_subtree(id)),
            call_type: self.call_type.map(|id| arena.copy_subtree(id)),
            is_static: self.is_static,
            full_property_name: self.full_property_name.clone(),
        }
    }
}

impl GetLexAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            multiname_index: self.multiname_index,
            type_item: self.type_item,
            call_type: self.call_type,
            is_static: self.is_static,
            full_property_name: self.full_property_name.clone(),
        }
    }
}

impl GetLexAvm2Item {
    /// Constructs the item (Java constructor; resolves
    /// `fullPropertyName` through the adapter).
    #[must_use]
    #[expect(clippy::too_many_arguments, reason = "Java constructor arity")]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        multiname_index: i32,
        constants: &Avm2ConstantPool,
        type_item: Option<crate::graph::item_arena::ItemId>,
        call_type: Option<crate::graph::item_arena::ItemId>,
        is_static: bool,
        used_deobfuscations: &HashSet<String>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            multiname_index,
            type_item,
            call_type,
            is_static,
            full_property_name: constants.multiname_get_name_with_namespace(
                multiname_index,
                used_deobfuscations,
                true,
            ),
        }
    }

    /// Raw property name (Java `getRawPropertyName`).
    #[must_use]
    pub fn get_raw_property_name(&self) -> String {
        self.full_property_name.to_raw_string()
    }

    /// Java `hashCode()` shape (`29`-based over the
    /// property name; the Java form hashes the FFDec
    /// `Multiname` object fields — approximated by the
    /// pool index here, parity only, following the
    /// `BinaryOpItemBase` precedent).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        29 * 3 + self.multiname_index
    }
}

impl GraphTargetItem for GetLexAvm2Item {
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
        if let Some(package_property) =
            get_lexical_package_property_name(self.multiname_index, local_data)
        {
            // Java GetLexAVM2Item.appendTo (:99):
            // getSrcData().localName = packageProperty.
            self.base().src_data_mut().local_name = Some(package_property.clone());
            return ItemTokens::literal_as3(&package_property);
        }
        let Some(constants) = &local_data.constants_avm2 else {
            let raw = self.full_property_name.to_raw_string();
            return ItemTokens::literal_as3(&raw);
        };
        let (local_name, mut custom_ns) = constants.multiname_get_name_and_custom_namespace(
            self.multiname_index,
            &local_data.used_deobfuscations,
            &local_data.fully_qualified_names,
            false,
            true,
            local_data.script_index,
        );
        let mut local_namespace = false;
        let global_namespace = constants.find_custom_ns_of_multiname(self.multiname_index, -1, -1);
        if custom_ns.is_none()
            && global_namespace
                .as_ref()
                .is_none_or(crate::graph::dotted_chain::DottedChain::is_empty)
        {
            let mut resolved = constants.find_custom_ns_of_multiname(
                self.multiname_index,
                local_data.class_index,
                -1,
            );
            if resolved
                .as_ref()
                .is_none_or(crate::graph::dotted_chain::DottedChain::is_empty)
            {
                resolved =
                    generated_namespace_for_multiname(local_data, constants, self.multiname_index);
            }
            if let Some(chain) = resolved.filter(|chain| !chain.is_empty()) {
                custom_ns = Some(chain);
                local_namespace = true;
            }
        }
        let mut prefix: String = String::new();
        if let Some(custom) = &custom_ns {
            // Java ambiguity via AbcIndexing
            // (GetLexAVM2Item.java:125): the namespace
            // prefix prints only for a local namespace
            // or a null/true ambiguity.
            let ambiguous: Option<bool> = if local_data.class_index > -1 {
                local_data.abc_index.as_ref().and_then(|abc_index| {
                    let abc = local_data.abc.as_ref()?;
                    let instance = abc
                        .instances
                        .get(usize::try_from(local_data.class_index).ok()?)?;
                    let full_class_name = constants.multiname_get_name_with_namespace(
                        i32::try_from(instance.name).unwrap_or(0),
                        &local_data.used_deobfuscations,
                        false,
                    );
                    let abc_pos = abc_index.abc_pos_of(abc);
                    abc_index.is_property_ambiguous(
                        abc_pos,
                        &local_name,
                        &full_class_name.to_string(),
                        true,
                        true,
                    )
                })
            } else {
                None
            };
            if local_namespace || ambiguous.is_none() || ambiguous == Some(true) {
                let ns_name = custom.get_last().to_string();
                // Java GetLexAVM2Item.java:119:
                // `printIdentifier(swf, used, true, nsname)`.
                let mut used = local_data.used_deobfuscations.clone();
                let identifier = crate::flash::identifiers_deobfuscation::print::print_identifier(
                    None,
                    &mut used,
                    true,
                    &ns_name,
                    &[],
                );
                prefix = format!("{identifier}::");
            }
        }
        ItemTokens::literal_as3(&format!("{prefix}{local_name}"))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        match &self.type_item {
            Some(type_item) => *type_item,
            None => crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed()),
        }
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<GetLexAvm2Item>()
            .is_some_and(|other_item| other_item.multiname_index == self.multiname_index)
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

impl Avm2Item for GetLexAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for GetLexAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

/// Generated namespace for a multiname (Java
/// `getGeneratedNamespace(Multiname,
/// constants)`).
fn generated_namespace_for_multiname(
    local_data: &LocalData,
    constants: &Avm2ConstantPool,
    multiname_index: i32,
) -> Option<DottedChain> {
    use crate::flash::abc::avm2::avm2_constant_pool::KIND_NAMESPACE;

    if constants.multiname_simple_namespace_kind(multiname_index) != KIND_NAMESPACE {
        return None;
    }
    let uri = constants
        .multiname_simple_namespace_name(multiname_index)?
        .to_raw_string();
    local_data.generated_namespace(&uri).cloned()
}
