// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.CoerceAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! `isDowncast`/`isAssignableTo` ported over
//! `LocalData.abc_index`, CoerceAVM2Item.java:154-209).

use std::any::Any;
use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::Abc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::abc::avm2::parser::script::abc_indexing::{AbcIndexing, ClassIndexRec};
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase, objects_value_equals};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::model::and_item::AndItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::or_item::OrItem;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::model::unbounded_type_item::UnboundedTypeItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::apply_type_avm2_item::ApplyTypeAvm2Item;
use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code, render_item_empty};
use super::integer_value_avm2_item::IntegerValueAvm2Item;

/// Whether a return-type item equals the expected
/// `TypeItem` (Java `TypeItem.equals`).
fn return_type_is(item: &dyn GraphTargetItem, expected: &TypeItem) -> bool {
    item.as_any()
        .downcast_ref::<TypeItem>()
        .is_some_and(|type_item| type_item.type_eq(expected))
}

/// Whether coercing `value` to `type_item` is a
/// downcast (Java `isDowncast`, CoerceAVM2Item.java:154-182).
/// Documented adaptation: the class lookup tries the
/// local ABC position first, then the null-ABC name
/// scan (Java `findClass(valueType, null, null)` keys
/// on type+package only).
fn is_downcast(
    abc_index: Option<&AbcIndexing>,
    value: &dyn GraphTargetItem,
    value_type: &dyn GraphTargetItem,
    type_item: &dyn GraphTargetItem,
    abc: Option<&Rc<Abc>>,
) -> bool {
    let Some(abc_index) = abc_index else {
        return false;
    };
    let Some(value_type_item) = value_type.as_any().downcast_ref::<TypeItem>() else {
        return false;
    };
    let Some(target_item) = type_item.as_any().downcast_ref::<TypeItem>() else {
        return false;
    };
    let not_coerced = value.get_not_coerced();
    if not_coerced.as_any().downcast_ref::<OrItem>().is_some()
        || not_coerced.as_any().downcast_ref::<AndItem>().is_some()
        || not_coerced
            .as_any()
            .downcast_ref::<TernarOpItem>()
            .is_some()
    {
        // AS3 gives them any type.
        return false;
    }
    let type_name = &target_item.full_type_name;
    let value_type_name = &value_type_item.full_type_name;
    if type_name == value_type_name || type_name.to_raw_string() == "Object" {
        return false;
    }
    if value_type_name.to_raw_string() == "Class" {
        // `new` on a Class value gives any type.
        return false;
    }
    if value_type_name.to_raw_string() == "Object" {
        return true;
    }
    let abc_pos = abc.and_then(|abc| abc_index.abc_pos_of(abc));
    let value_type_str = value_type_name.to_string();
    let Some(ci) = abc_index
        .find_class(&value_type_str, abc_pos, None)
        .or_else(|| abc_index.find_class(&value_type_str, None, None))
        .cloned()
    else {
        return false;
    };
    let mut visited = HashSet::new();
    let assignable = is_assignable_to(abc_index, &ci, type_name, &mut visited);
    assignable == Some(false)
}

/// Whether a class is a type or one of its subtypes
/// (Java `isAssignableTo`, CoerceAVM2Item.java:191-209);
/// `None` = part of the hierarchy unknown. The
/// visited set keys on `(abc_pos, index)` (Java
/// `ClassIndex` equality also compares parent/script).
fn is_assignable_to(
    abc_index: &AbcIndexing,
    ci: &ClassIndexRec,
    type_name: &DottedChain,
    visited: &mut HashSet<(usize, usize)>,
) -> Option<bool> {
    if !visited.insert((ci.abc_pos, ci.index)) {
        return Some(false);
    }
    let abc_rc = abc_index.abcs().get(ci.abc_pos)?.clone();
    let instance = abc_rc.instances.get(ci.index)?;
    let pool = Avm2ConstantPool::new(abc_rc.clone());
    let own_name = pool.multiname_get_name_with_namespace(
        i32::try_from(instance.name).unwrap_or(0),
        &HashSet::new(),
        false,
    );
    if *type_name == own_name {
        return Some(true);
    }
    let mut supers: Vec<u32> = Vec::new();
    if instance.super_name > 0 {
        supers.push(instance.super_name);
    }
    supers.extend(instance.interfaces.iter().copied());
    let mut unknown = false;
    for sup in supers {
        let super_name = pool.multiname_get_name_with_namespace(
            i32::try_from(sup).unwrap_or(0),
            &HashSet::new(),
            false,
        );
        if *type_name == super_name {
            return Some(true);
        }
        let super_str = super_name.to_string();
        let Some(sci) = abc_index
            .find_class(&super_str, Some(ci.abc_pos), None)
            .or_else(|| abc_index.find_class(&super_str, None, None))
            .cloned()
        else {
            unknown = true;
            continue;
        };
        match is_assignable_to(abc_index, &sci, type_name, visited) {
            None => unknown = true,
            Some(true) => return Some(true),
            Some(false) => {}
        }
    }
    if unknown { None } else { Some(false) }
}

/// Coerce item (Java `CoerceAVM2Item`).
#[derive(Debug)]
pub struct CoerceAvm2Item {
    avm2: Avm2ItemBase,
    /// Type (Java `typeObj`).
    pub type_obj: Box<dyn GraphTargetItem>,
}

impl Clone for CoerceAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            type_obj: self.type_obj.clone_box(),
        }
    }
}

impl CoerceAvm2Item {
    /// Constructs the item (Java constructor; precedence
    /// and wrapped value from the coerced value).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        value: Box<dyn GraphTargetItem>,
        type_obj: Box<dyn GraphTargetItem>,
    ) -> Self {
        let precedence = value.get_precedence();
        Self {
            avm2: Avm2ItemBase::new_with_value(
                instruction,
                line_start_ins,
                precedence,
                Some(value),
            ),
            type_obj,
        }
    }

    /// The coerced value (Java base `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<&dyn GraphTargetItem> {
        self.avm2.base.value.as_deref()
    }

    /// Java `hashCode()` (`67`-based over the type;
    /// child hash via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        67 * 5 + objects_hash_code(Some(self.type_obj.as_ref()))
    }
}

impl GraphTargetItem for CoerceAvm2Item {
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
        visitor.visit(self.type_obj.as_ref());
        if let Some(value) = self.get_value() {
            visitor.visit(value);
        }
    }

    fn append_to(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        // Same for ConvertAVM2Item (upstream note).
        let display_coerce;
        let Some(value) = self.get_value() else {
            return;
        };
        let value_return_type = value.return_type();
        let type_name = render_item_empty(self.type_obj.as_ref());
        match type_name.as_str() {
            "Boolean" => {
                display_coerce = !return_type_is(value_return_type.as_ref(), &TypeItem::boolean());
            }
            "Number" => {
                display_coerce = !return_type_is(value_return_type.as_ref(), &TypeItem::int())
                    && !return_type_is(value_return_type.as_ref(), &TypeItem::number())
                    && !return_type_is(
                        value_return_type.as_ref(),
                        &TypeItem::from_name(Some("uint")),
                    );
            }
            "float" => {
                display_coerce = !return_type_is(value_return_type.as_ref(), &TypeItem::int())
                    && !return_type_is(
                        value_return_type.as_ref(),
                        &TypeItem::from_name(Some("float")),
                    )
                    && !return_type_is(
                        value_return_type.as_ref(),
                        &TypeItem::from_name(Some("uint")),
                    );
            }
            "int" => {
                display_coerce = !return_type_is(value_return_type.as_ref(), &TypeItem::int());
            }
            "uint" => {
                if return_type_is(value_return_type.as_ref(), &TypeItem::int())
                    && let Some(int_value) = value.as_any().downcast_ref::<IntegerValueAvm2Item>()
                {
                    display_coerce = int_value.value < 0;
                } else {
                    display_coerce = !return_type_is(
                        value_return_type.as_ref(),
                        &TypeItem::from_name(Some("uint")),
                    );
                }
            }
            // "*" and "String" never display; the default
            // arm displays only downcasts (Java `isDowncast`).
            _ => {
                display_coerce = is_downcast(
                    local_data.abc_index.as_deref(),
                    value,
                    value_return_type.as_ref(),
                    self.type_obj.as_ref(),
                    local_data.abc.as_ref(),
                );
            }
        }
        if display_coerce {
            self.type_obj.append_to(writer, local_data);
            writer.append("(");
        }
        value.append_to(writer, local_data);
        if display_coerce {
            writer.append(")");
        }
    }

    fn get_not_coerced(&self) -> Box<dyn GraphTargetItem> {
        match self.get_value() {
            Some(value) => value.get_not_coerced(),
            None => self.clone_box(),
        }
    }

    fn get_not_coerced_no_dup(&self) -> Box<dyn GraphTargetItem> {
        match self.get_value() {
            Some(value) => value.get_not_coerced_no_dup(),
            None => self.clone_box(),
        }
    }

    fn is_compile_time(&self) -> bool {
        let type_name = render_item_empty(self.type_obj.as_ref());
        match type_name.as_str() {
            "String" | "Boolean" | "int" | "uint" | "Number" | "float" | "float4" => {
                self.get_value().is_some_and(
                    crate::graph::graph_target_item::GraphTargetItem::is_converted_compile_time,
                )
            }
            _ => false,
        }
    }

    fn get_result(&self) -> Option<EcmaValue> {
        let value = self.get_value()?;
        let result = value.get_result()?;
        let type_name = render_item_empty(self.type_obj.as_ref());
        match type_name.as_str() {
            "String" => match result {
                EcmaValue::Null | EcmaValue::Undefined => Some(EcmaValue::Null),
                _ => Some(EcmaValue::Str(result.to_string_value())),
            },
            _ => Some(result),
        }
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        let any = self.type_obj.as_ref().as_any();
        if any.downcast_ref::<UnboundedTypeItem>().is_some()
            || any.downcast_ref::<ApplyTypeAvm2Item>().is_some()
            || any.downcast_ref::<TypeItem>().is_some()
        {
            return self.type_obj.clone_box();
        }
        Box::new(TypeItem::from_name(Some(&render_item_empty(
            self.type_obj.as_ref(),
        ))))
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
            .downcast_ref::<CoerceAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.type_obj.as_ref(), other_item.type_obj.as_ref())
                    && match (self.get_value(), other_item.get_value()) {
                        (None, None) => true,
                        (Some(a), Some(b)) => objects_value_equals(a, b),
                        _ => false,
                    }
            })
    }
}

impl Avm2Item for CoerceAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for CoerceAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
