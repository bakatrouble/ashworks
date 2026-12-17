// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.xfl.ComponentCollectionConverter`:
//! recognizes the complete collection-copy loop
//! emitted by Flash (DataProvider population) without
//! executing it, and serializes it back to the
//! Inspector collection string.
//!
//! Documented deviations: `WhileItem` command /
//! expression lists port as `Option<Vec<_>>` (`None`
//! reads as a mismatch, Java lists are non-null after
//! graph construction); numeric `data` cell rendering
//! uses ECMA number-to-string (Java
//! `String.valueOf(Number)` — see
//! `initializer_analysis` module doc).

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item;
use crate::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
use crate::flash::abc::avm2::model::construct_prop_avm2_item::ConstructPropAvm2Item;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use crate::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::operations::lt_avm2_item::LtAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::integer_value_type_item::IntegerValueTypeItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::model::while_item::WhileItem;

use crate::flash::xfl::component_definition::ComponentParameter;
use crate::flash::xfl::initializer_analysis::{is_number_value_item, item_name, qualified_name};

/// Recognized collection construction (Java
/// `Result`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComponentCollectionResult {
    /// DataProvider class (Java `providerClass`).
    pub provider_class: Option<String>,
    /// Item class (Java `itemClass`).
    pub item_class: Option<String>,
    /// Rows as ordered name/value pairs (Java
    /// `rows` LinkedHashMaps).
    pub rows: Vec<Vec<(String, String)>>,
}

impl ComponentCollectionResult {
    /// Serializes to the Inspector collection string
    /// (Java `Result.serialize`).
    #[must_use]
    pub fn serialize(&self, schema: &ComponentParameter) -> Option<String> {
        if schema.parameter_type != "Collection" {
            return None;
        }
        let header: Vec<&str> = schema.default_value.split(", ").collect();
        if header.len() != 5
            || self.provider_class.as_deref() != Some(header[0])
            || self.item_class.as_deref() != Some(header[1])
        {
            return None;
        }
        if self.rows.is_empty() {
            return Some(schema.default_value.clone());
        }
        let columns: Vec<String> = self.rows[0].iter().map(|(name, _)| name.clone()).collect();
        let mut values: Vec<String> = vec![
            header[0].to_string(),
            header[1].to_string(),
            header[2].to_string(),
            columns.len().to_string(),
        ];
        for column in &columns {
            values.push(column.clone());
            values.push("5".to_string()); // CS6 String column
            values.push(String::new());
            values.push(String::new());
        }
        values.push(self.rows.len().to_string());
        for row in &self.rows {
            let row_keys: Vec<&str> = row.iter().map(|(name, _)| name.as_str()).collect();
            let first_keys: Vec<&str> =
                self.rows[0].iter().map(|(name, _)| name.as_str()).collect();
            if row_keys.len() != first_keys.len()
                || row_keys.iter().any(|key| !first_keys.contains(key))
            {
                return None;
            }
            for column in &columns {
                let value = row
                    .iter()
                    .find(|(name, _)| name == column)
                    .map_or("", |(_, value)| value.as_str());
                // Keep unsupported multiline values in
                // the original AS initializer.
                if value.contains('\n') || value.contains('\r') {
                    return None;
                }
                values.push(escape_collection_value(value));
            }
        }
        Some(values.join(", "))
    }

    /// Recognizes the collection-copy loop starting
    /// at `start` (Java static `read`).
    #[allow(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "faithful port of the Java read recognizer"
    )]
    #[must_use]
    pub fn read(
        pool: &Avm2ConstantPool,
        items: &[Box<dyn GraphTargetItem>],
        start: usize,
    ) -> Option<ComponentCollectionResult> {
        if start + 4 >= items.len() {
            return None;
        }
        let provider = set_local(items[start].as_ref())?;
        let array = set_local(items[start + 1].as_ref())?;
        let index = set_local(items[start + 2].as_ref())?;
        let array_value = set_local_value(array)?;
        array_value
            .get_not_coerced()
            .as_any()
            .downcast_ref::<NewArrayAvm2Item>()?;
        let index_value = set_local_value(index)?;
        if index_value
            .as_any()
            .downcast_ref::<IntegerValueAvm2Item>()
            .is_none_or(|item| item.int_value() != 0)
        {
            return None;
        }
        let loop_item = items[start + 3].as_any().downcast_ref::<WhileItem>()?;
        let final_assignment = items[start + 4]
            .as_any()
            .downcast_ref::<SetPropertyAvm2Item>()?;
        let expression = loop_item.expression.as_ref()?;
        if expression.len() != 1 {
            return None;
        }
        let condition = expression[0].as_any().downcast_ref::<LtAvm2Item>()?;
        let commands = loop_item.commands.as_ref()?;
        if commands.len() != 5 {
            return None;
        }
        let item = set_local(commands[0].as_ref())?;
        let object = set_local(commands[1].as_ref())?;
        if register(condition.get_left_side()) != index.reg_index
            || !property(
                condition.get_right_side(),
                array.reg_index,
                -1,
                Some("length"),
            )
            || !property(
                set_local_value(object)?,
                array.reg_index,
                index.reg_index,
                None,
            )
        {
            return None;
        }
        let copy = commands[2].as_any().downcast_ref::<ForInAvm2Item>()?;
        let add = commands[3]
            .as_any()
            .downcast_ref::<CallPropertyAvm2Item>()?;
        let inc = commands[4].as_any().downcast_ref::<IncLocalAvm2Item>()?;
        if inc.reg_index != index.reg_index {
            return None;
        }
        let key = register(copy.expression.object.as_ref());
        let copy_commands = copy.commands.as_ref()?;
        if register(copy.expression.collection.as_ref()) != object.reg_index
            || copy_commands.len() != 1
        {
            return None;
        }
        let assignment = copy_commands[0]
            .as_any()
            .downcast_ref::<SetPropertyAvm2Item>()?;
        let registers = [
            provider.reg_index,
            array.reg_index,
            index.reg_index,
            item.reg_index,
            object.reg_index,
            key,
        ];
        let distinct = registers
            .iter()
            .enumerate()
            .all(|(i, reg)| !registers[..i].contains(reg));
        if !distinct
            || registers.iter().any(|reg| *reg <= 0)
            || register(assignment.object.as_ref()) != item.reg_index
            || !property_name(assignment.property_name.as_ref(), key, None)
            || !property(assignment_value(assignment)?, object.reg_index, key, None)
            || register(add.receiver.as_ref()) != provider.reg_index
            || !property_name(add.property_name.as_ref(), -1, Some("addItem"))
            || add.arguments.len() != 1
            || register(add.arguments[0].as_ref()) != item.reg_index
            || register(final_assignment_value(final_assignment)?) != provider.reg_index
        {
            return None;
        }
        let mut result = ComponentCollectionResult {
            provider_class: construction(pool, set_local_value(provider)?),
            item_class: construction(pool, set_local_value(item)?),
            rows: Vec::new(),
        };
        if result.provider_class.as_deref() != Some("fl.data.DataProvider")
            || !matches!(
                result.item_class.as_deref(),
                Some("fl.data.SimpleCollectionItem" | "fl.data.TileListCollectionItem")
            )
        {
            return None;
        }
        let uncoerced_array = array_value.get_not_coerced();
        let new_array = uncoerced_array
            .as_any()
            .downcast_ref::<NewArrayAvm2Item>()?;
        for row in &new_array.values {
            let new_object = row.as_any().downcast_ref::<NewObjectAvm2Item>()?;
            let mut values: Vec<(String, String)> = Vec::new();
            for pair in &new_object.pairs {
                let pair_value: &dyn GraphTargetItem = pair.base().value.as_deref()?;
                let name_item = pair.name.as_any().downcast_ref::<StringAvm2Item>()?;
                let EcmaValue::Str(name) = name_item.get_result()? else {
                    return None;
                };
                let value = if pair_value
                    .as_any()
                    .downcast_ref::<StringAvm2Item>()
                    .is_some()
                {
                    match pair_value.get_result()? {
                        EcmaValue::Str(text) => text,
                        _ => return None,
                    }
                } else if name == "data"
                    && (is_number_value_item(pair_value)
                        || pair_value.as_any().downcast_ref::<TrueItem>().is_some()
                        || pair_value.as_any().downcast_ref::<FalseItem>().is_some()
                        || pair_value.as_any().downcast_ref::<NullAvm2Item>().is_some())
                {
                    if pair_value.as_any().downcast_ref::<NullAvm2Item>().is_some() {
                        "null".to_string()
                    } else {
                        pair_value.get_result()?.to_string_value()
                    }
                } else {
                    return None;
                };
                let valid_name = name == "label"
                    || if result.item_class.as_deref() == Some("fl.data.SimpleCollectionItem") {
                        name == "data"
                    } else {
                        name == "source"
                    };
                if !valid_name || values.iter().any(|(existing, _)| existing == &name) {
                    return None;
                }
                values.push((name, value));
            }
            result.rows.push(values);
        }
        Some(result)
    }
}

/// Unwraps a declaration to its set-local assignment
/// (Java `setLocal`).
fn set_local(item: &dyn GraphTargetItem) -> Option<&SetLocalAvm2Item> {
    let target: &dyn GraphTargetItem =
        if let Some(declaration) = item.as_any().downcast_ref::<DeclarationAvm2Item>() {
            declaration.assignment.as_ref()
        } else {
            item
        };
    target.as_any().downcast_ref::<SetLocalAvm2Item>()
}

/// Assigned value of a set-local (Java `value`
/// field, held in the shared base slot).
fn set_local_value(item: &SetLocalAvm2Item) -> Option<&dyn GraphTargetItem> {
    item.base().value.as_deref()
}

/// Assigned value of a set-property (Java `value`
/// field, held in the shared base slot).
fn assignment_value(item: &SetPropertyAvm2Item) -> Option<&dyn GraphTargetItem> {
    item.base().value.as_deref()
}

/// Assigned value of the final set-property.
fn final_assignment_value(item: &SetPropertyAvm2Item) -> Option<&dyn GraphTargetItem> {
    assignment_value(item)
}

/// Local register index after uncoercing (Java
/// `register`).
fn register(item: &dyn GraphTargetItem) -> i32 {
    let uncoerced = item.get_not_coerced();
    uncoerced
        .as_any()
        .downcast_ref::<LocalRegAvm2Item>()
        .map_or(-1, |reg| reg.reg_index)
}

/// Constructed class qualified name (Java
/// `construction`).
fn construction(pool: &Avm2ConstantPool, value: &dyn GraphTargetItem) -> Option<String> {
    let uncoerced = value.get_not_coerced();
    let construct = uncoerced.as_any().downcast_ref::<ConstructPropAvm2Item>()?;
    if !construct.args.is_empty() {
        return None;
    }
    let multiname = construct
        .property_name
        .as_any()
        .downcast_ref::<FullMultinameAvm2Item>()?;
    let find = construct
        .object
        .as_any()
        .downcast_ref::<FindPropertyAvm2Item>()?;
    if multiname.name.is_some()
        || multiname.namespace.is_some()
        || !construct
            .property_name
            .item_equals(find.property_name.as_ref())
    {
        return None;
    }
    Some(qualified_name(pool, multiname.multiname_index))
}

/// `object.name`/`object[<reg>]` match (Java
/// `property`).
fn property(item: &dyn GraphTargetItem, object_reg: i32, index: i32, name: Option<&str>) -> bool {
    let uncoerced = item.get_not_coerced();
    let Some(get) = uncoerced.as_any().downcast_ref::<GetPropertyAvm2Item>() else {
        return false;
    };
    register(get.object.as_ref()) == object_reg
        && property_name(get.property_name.as_ref(), index, name)
}

/// Multiname shape match (Java `propertyName`).
fn property_name(item: &dyn GraphTargetItem, index: i32, name: Option<&str>) -> bool {
    let Some(multiname) = item.as_any().downcast_ref::<FullMultinameAvm2Item>() else {
        return false;
    };
    if multiname.namespace.is_some() {
        return false;
    }
    match name {
        None => multiname
            .name
            .as_ref()
            .is_some_and(|name| register(name.as_ref()) == index),
        Some(expected) => multiname.name.is_none() && item_name(item).as_deref() == Some(expected),
    }
}

/// Collection cell escaping (Java chained replaces;
/// evaluation order preserved — `&` first, `,` last
/// producing `&amp;#2C`).
fn escape_collection_value(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace(',', "&amp;#2C")
}
