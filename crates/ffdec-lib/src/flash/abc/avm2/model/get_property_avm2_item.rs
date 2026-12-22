// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.GetPropertyAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! `getResult` / converted-compile-time ECMA typing
//! deferred until the ecma `ObjectType`/`EcmaType` port
//! — the port `EcmaValue` has no object variant — so
//! `get_result` is `None` and the converted-compile-time
//! trait default (Java fallback) applies; the Java
//! `NewArray`/`NewObject` empty-literal compile-time
//! cases likewise wait for those items).

use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::ecma::{EcmaType, ecma_type_of};
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, format_property_tokens, objects_hash_code};
use super::find_property_avm2_item::FindPropertyAvm2Item;
use super::full_multiname_avm2_item::FullMultinameAvm2Item;

/// Get-property item (Java `GetPropertyAVM2Item`).
#[derive(Debug)]
pub struct GetPropertyAvm2Item {
    avm2: Avm2ItemBase,
    /// Object (Java `object`).
    pub object: crate::graph::item_arena::ItemId,
    /// Property name (Java `propertyName`).
    pub property_name: crate::graph::item_arena::ItemId,
    /// Declared type (Java `type`).
    pub type_item: Option<crate::graph::item_arena::ItemId>,
    /// Call type (Java `callType`).
    pub call_type: Option<crate::graph::item_arena::ItemId>,
    /// Static flag (Java `isStatic`).
    pub is_static: bool,
    /// Null-condition (`?.`) flag (Java `nullCondition`).
    pub null_condition: bool,
}

impl GetPropertyAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: arena.copy_subtree(self.object),
            property_name: arena.copy_subtree(self.property_name),
            type_item: self.type_item.map(|id| arena.copy_subtree(id)),
            call_type: self.call_type.map(|id| arena.copy_subtree(id)),
            is_static: self.is_static,
            null_condition: self.null_condition,
        }
    }
}

impl GetPropertyAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object,
            property_name: self.property_name,
            type_item: self.type_item,
            call_type: self.call_type,
            is_static: self.is_static,
            null_condition: self.null_condition,
        }
    }
}

impl GetPropertyAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: crate::graph::item_arena::ItemId,
        property_name: crate::graph::item_arena::ItemId,
        type_item: Option<crate::graph::item_arena::ItemId>,
        call_type: Option<crate::graph::item_arena::ItemId>,
        is_static: bool,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            object,
            property_name,
            type_item,
            call_type,
            is_static,
            null_condition: false,
        }
    }

    /// Java `hashCode()` (`97`-based over object and
    /// property name; child hashes via
    /// `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 3;
        hash =
            97 * hash + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.object)));
        hash = 97 * hash
            + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(
                self.property_name,
            )));
        hash
    }
}

/// Java constructor-name branch shared by
/// `isConvertedCompileTime`/`getResultAsString`
/// (GetPropertyAVM2Item.java:84-132): object is
/// compile-time and the property name item statically
/// evaluates to `"constructor"`.
fn has_constructor_name(item: &GetPropertyAvm2Item) -> bool {
    if !crate::graph::item_arena::with_item(item.object, |item| item.is_compile_time())
        .unwrap_or_default()
    {
        return false;
    }
    let prop_rc = crate::graph::unit_arena::must_rc(item.property_name);
    let Some(fm) = prop_rc.as_any().downcast_ref::<FullMultinameAvm2Item>() else {
        return false;
    };
    let Some(name_id) = fm.name else {
        return false;
    };
    let name_rc = crate::graph::unit_arena::must_rc(name_id);
    name_rc.is_compile_time()
        && name_rc.get_result() == Some(EcmaValue::Str("constructor".to_string()))
}

impl GraphTargetItem for GetPropertyAvm2Item {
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
        visitor.visit(self.object);
        visitor.visit(self.property_name);
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        format_property_tokens(
            self.object,
            self.property_name,
            local_data,
            self.is_static,
            self.null_condition,
        )
    }

    fn is_compile_time(&self) -> bool {
        // Java GetPropertyAVM2Item.isCompileTime
        // (:104-118): simple-value object, or an empty
        // NewArray/NewObject (6e-108).
        if SimpleValue::is_simple_value(&**crate::graph::unit_arena::must_rc(self.object)) {
            return true;
        }
        if let Some(new_array) = crate::graph::unit_arena::must_rc(self.object)
            .as_any()
            .downcast_ref::<super::new_array_avm2_item::NewArrayAvm2Item>()
            && new_array.values.is_empty()
        {
            return true;
        }
        if let Some(new_object) = crate::graph::unit_arena::must_rc(self.object)
            .as_any()
            .downcast_ref::<super::new_object_avm2_item::NewObjectAvm2Item>()
            && new_object.pairs.is_empty()
        {
            return true;
        }
        false
    }

    fn is_converted_compile_time(&self) -> bool {
        // Java GetPropertyAVM2Item.isConvertedCompileTime
        // (:84-101).
        if has_constructor_name(self) {
            let obj = crate::graph::item_arena::with_item(self.object, |item| item.get_result())
                .unwrap_or_default();
            let ecma_type = ecma_type_of(obj.as_ref());
            if ecma_type != EcmaType::Object && ecma_type.class_name().is_some() {
                return true;
            }
            if matches!(obj, Some(EcmaValue::Object(_) | EcmaValue::Array(_))) {
                return true;
            }
        }
        self.is_compile_time()
    }

    fn get_result_as_string(&self) -> String {
        // Java GetPropertyAVM2Item.getResultAsString
        // (:117-132); fallback is the trait default body
        // (super.getResultAsString()).
        if has_constructor_name(self) {
            let obj = crate::graph::item_arena::with_item(self.object, |item| item.get_result())
                .unwrap_or_default();
            let ecma_type = ecma_type_of(obj.as_ref());
            if ecma_type != EcmaType::Object
                && let Some(class_name) = ecma_type.class_name()
            {
                return format!("[class {class_name}]");
            }
            if matches!(obj, Some(EcmaValue::Object(_) | EcmaValue::Array(_))) {
                return "[class Object]".to_string();
            }
        }
        self.get_result()
            .map_or_else(|| "null".to_string(), |value| value.to_string_value())
    }

    fn get_result(&self) -> Option<EcmaValue> {
        // Java GetPropertyAVM2Item.getResult (:141-156).
        let object_result =
            crate::graph::item_arena::with_item(self.object, |item| item.get_result())
                .unwrap_or_default();
        let ecma_type = ecma_type_of(object_result.as_ref());
        if ecma_type != EcmaType::Object
            && let Some(prop_name) = crate::graph::unit_arena::must_rc(self.property_name)
                .as_any()
                .downcast_ref::<FullMultinameAvm2Item>()
                .and_then(|item| item.resolved_multiname_name.clone())
        {
            return ecma_type.get_property(object_result.as_ref(), &prop_name);
        }
        if let Some(new_array) = crate::graph::unit_arena::must_rc(self.object)
            .as_any()
            .downcast_ref::<super::new_array_avm2_item::NewArrayAvm2Item>()
            && new_array.values.is_empty()
        {
            return Some(EcmaValue::Undefined);
        }
        if let Some(new_object) = crate::graph::unit_arena::must_rc(self.object)
            .as_any()
            .downcast_ref::<super::new_object_avm2_item::NewObjectAvm2Item>()
            && new_object.pairs.is_empty()
        {
            return Some(EcmaValue::Undefined);
        }
        None
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        if let Some(fprop) = crate::graph::unit_arena::must_rc(self.object)
            .as_any()
            .downcast_ref::<FindPropertyAvm2Item>()
            && let Some(fmul) = crate::graph::unit_arena::must_rc(fprop.property_name)
                .as_any()
                .downcast_ref::<FullMultinameAvm2Item>()
            && objects_value_equals(self.property_name, fprop.property_name)
        {
            match fmul.resolved_multiname_name.as_deref() {
                Some("NaN") => {
                    return crate::graph::item_arena::alloc_current(Box::new(TypeItem::number()));
                }
                Some("undefined") => {
                    return crate::graph::item_arena::alloc_current(
                        Box::new(TypeItem::undefined()),
                    );
                }
                _ => {}
            }
        }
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
            .downcast_ref::<GetPropertyAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object, other_item.object)
                    && objects_value_equals(self.property_name, other_item.property_name)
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

impl Avm2Item for GetPropertyAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for GetPropertyAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
