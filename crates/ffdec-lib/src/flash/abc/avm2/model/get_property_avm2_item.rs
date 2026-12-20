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
    pub object: Box<dyn GraphTargetItem>,
    /// Property name (Java `propertyName`).
    pub property_name: Box<dyn GraphTargetItem>,
    /// Declared type (Java `type`).
    pub type_item: Option<Box<dyn GraphTargetItem>>,
    /// Call type (Java `callType`).
    pub call_type: Option<Box<dyn GraphTargetItem>>,
    /// Static flag (Java `isStatic`).
    pub is_static: bool,
    /// Null-condition (`?.`) flag (Java `nullCondition`).
    pub null_condition: bool,
}

impl Clone for GetPropertyAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object.clone_box(),
            property_name: self.property_name.clone_box(),
            type_item: self.type_item.as_ref().map(|item| item.clone_box()),
            call_type: self.call_type.as_ref().map(|item| item.clone_box()),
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
        object: Box<dyn GraphTargetItem>,
        property_name: Box<dyn GraphTargetItem>,
        type_item: Option<Box<dyn GraphTargetItem>>,
        call_type: Option<Box<dyn GraphTargetItem>>,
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
        hash = 97 * hash + objects_hash_code(Some(self.object.as_ref()));
        hash = 97 * hash + objects_hash_code(Some(self.property_name.as_ref()));
        hash
    }
}

/// Java constructor-name branch shared by
/// `isConvertedCompileTime`/`getResultAsString`
/// (GetPropertyAVM2Item.java:84-132): object is
/// compile-time and the property name item statically
/// evaluates to `"constructor"`.
fn has_constructor_name(item: &GetPropertyAvm2Item) -> bool {
    if !item.object.is_compile_time() {
        return false;
    }
    let Some(name_item) = item
        .property_name
        .as_any()
        .downcast_ref::<FullMultinameAvm2Item>()
        .and_then(|fm| fm.name.as_deref())
    else {
        return false;
    };
    name_item.is_compile_time()
        && name_item.get_result() == Some(EcmaValue::Str("constructor".to_string()))
}

impl GraphTargetItem for GetPropertyAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.object.as_ref());
        visitor.visit(self.property_name.as_ref());
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as3::Tokens::new();
        out.append(
            format_property_tokens(
                self.object.as_ref(),
                self.property_name.as_ref(),
                local_data,
                self.is_static,
                self.null_condition,
            )
            .into_as3(),
        );
        ItemTokens::As3(out)
    }

    fn is_compile_time(&self) -> bool {
        // Java GetPropertyAVM2Item.isCompileTime
        // (:104-118): simple-value object, or an empty
        // NewArray/NewObject (6e-108).
        if SimpleValue::is_simple_value(self.object.as_ref()) {
            return true;
        }
        if let Some(new_array) = self
            .object
            .as_any()
            .downcast_ref::<super::new_array_avm2_item::NewArrayAvm2Item>()
            && new_array.values.is_empty()
        {
            return true;
        }
        if let Some(new_object) = self
            .object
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
            let obj = self.object.get_result();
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
            let obj = self.object.get_result();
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
        let object_result = self.object.get_result();
        let ecma_type = ecma_type_of(object_result.as_ref());
        if ecma_type != EcmaType::Object
            && let Some(prop_name) = self
                .property_name
                .as_any()
                .downcast_ref::<FullMultinameAvm2Item>()
                .and_then(|item| item.resolved_multiname_name.clone())
        {
            return ecma_type.get_property(object_result.as_ref(), &prop_name);
        }
        if let Some(new_array) = self
            .object
            .as_any()
            .downcast_ref::<super::new_array_avm2_item::NewArrayAvm2Item>()
            && new_array.values.is_empty()
        {
            return Some(EcmaValue::Undefined);
        }
        if let Some(new_object) = self
            .object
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

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        if let Some(fprop) = self
            .object
            .as_ref()
            .as_any()
            .downcast_ref::<FindPropertyAvm2Item>()
            && let Some(fmul) = fprop
                .property_name
                .as_ref()
                .as_any()
                .downcast_ref::<FullMultinameAvm2Item>()
            && objects_value_equals(self.property_name.as_ref(), fmul)
        {
            match fmul.resolved_multiname_name.as_deref() {
                Some("NaN") => return Box::new(TypeItem::number()),
                Some("undefined") => return Box::new(TypeItem::undefined()),
                _ => {}
            }
        }
        match &self.type_item {
            Some(type_item) => type_item.clone_box(),
            None => TypeItem::unbounded_boxed(),
        }
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        other
            .as_any()
            .downcast_ref::<GetPropertyAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object.as_ref(), other_item.object.as_ref())
                    && objects_value_equals(
                        self.property_name.as_ref(),
                        other_item.property_name.as_ref(),
                    )
            })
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
