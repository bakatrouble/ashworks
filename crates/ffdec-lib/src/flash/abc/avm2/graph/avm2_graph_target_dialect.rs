// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.graph.AVM2GraphTargetDialect`.
//!
//! `copy_coerce` arms for `ConvertAVM2Item`/
//! `CoerceAVM2Item` landed with the model items
//! (6e-97). Numeric `val_to_item`:
//! Java distinguishes Long/Integer/Double by the Java type
//! of the value; the port's `EcmaValue::Number(f64)` has no
//! such distinction — integral values in i32 range map to
//! `IntegerValueAVM2Item`, others to `DoubleValueAVM2Item`
//! (documented mapping). The temporary-declaration writer
//! always appends the value (port trait has no null value).

use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::name_value_pair::NameValuePair;
use crate::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use crate::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::true_item::TrueItem;

/// AVM2 dialect (Java `AVM2GraphTargetDialect`, singleton
/// `INSTANCE`).
#[derive(Debug, Default)]
pub struct Avm2GraphTargetDialect;

impl Avm2GraphTargetDialect {
    /// Shared instance (Java `INSTANCE`).
    #[must_use]
    pub fn instance() -> Rc<dyn GraphTargetDialect> {
        Rc::new(Self)
    }

    fn dialect_ref() -> Rc<dyn GraphTargetDialect> {
        Self::instance()
    }
}

impl GraphTargetDialect for Avm2GraphTargetDialect {
    fn get_name(&self) -> String {
        "AVM2".to_string()
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "range-checked against i32 bounds above"
    )]
    fn val_to_item(&self, value: &EcmaValue) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(match value {
            EcmaValue::Bool(true) => Box::new(TrueItem::new(Some(Self::dialect_ref()), None, None)),
            EcmaValue::Bool(false) => {
                Box::new(FalseItem::new(Some(Self::dialect_ref()), None, None))
            }
            EcmaValue::Undefined => Box::new(UndefinedAvm2Item::new(None, None)),
            EcmaValue::Null => Box::new(NullAvm2Item::new(None, None)),
            EcmaValue::Number(number) => {
                if number.fract() == 0.0
                    && *number >= f64::from(i32::MIN)
                    && *number <= f64::from(i32::MAX)
                {
                    Box::new(IntegerValueAvm2Item::new(None, None, *number as i32))
                } else {
                    Box::new(DoubleValueAvm2Item::new(None, None, *number))
                }
            }
            EcmaValue::Str(text) => Box::new(StringAvm2Item::new(None, None, text.clone())),
            // Java valToItem ArrayType/ObjectType arms
            // (AVM2GraphTargetDialect.java:91-106).
            EcmaValue::Array(array) => Box::new(NewArrayAvm2Item::new(
                None,
                None,
                array.values().iter().map(|v| self.val_to_item(v)).collect(),
            )),
            // Java valToItem has no Decimal128/Float4 arms
            // (returns null); the item forms are the port
            // stand-ins.
            EcmaValue::Decimal(decimal) => Box::new(
                crate::flash::abc::avm2::model::decimal_value_avm2_item::DecimalValueAvm2Item::new(
                    None,
                    None,
                    decimal.clone(),
                ),
            ),
            EcmaValue::Float4(float4) => Box::new(
                crate::flash::abc::avm2::model::float4_value_avm2_item::Float4ValueAvm2Item::new(
                    None,
                    None,
                    float4.values,
                ),
            ),
            // Java valToItem returns null for NotCompileTime
            // (no instanceof arm matches); the item form is
            // the port stand-in (NCT unification).
            EcmaValue::NotCompileTime(_) => Box::new(
                crate::graph::not_compile_time_item::NotCompileTimeItem::new(None, None, None),
            ),
            EcmaValue::Object(object) => Box::new(NewObjectAvm2Item::new(
                None,
                None,
                object
                    .get_attribute_names()
                    .map(|name| {
                        crate::graph::item_arena::alloc_current(Box::new(NameValuePair::new(
                            self.val_to_item(&EcmaValue::Str(name.clone())),
                            Some(self.val_to_item(&object.get_attribute(name))),
                        )))
                    })
                    .collect(),
            )),
        })
    }

    fn does_allow_multilevel_breaks(&self) -> bool {
        true
    }

    fn temporary_declaration_tokens(
        &self,
        local_data: &LocalData,
        suffix: &str,
        temp_index: i32,
        value: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_tokens::ItemTokens {
        let value_toks = crate::graph::item_arena::with_item(value, |item| {
            item.tokens_try_with(value, local_data, "", false)
                .render_as3()
        })
        .unwrap_or_default();
        crate::graph::item_tokens::ItemTokens::literal_as3(&format!(
            "var _temp{suffix}_{temp_index}:* = {value_toks}"
        ))
    }

    /// Copy coerce (Java `copyCoerce`,
    /// AVM2GraphTargetDialect.java:129-137): re-wrap the
    /// new value in the original item's convert/coerce
    /// kind with its src/line-start/type; identity
    /// otherwise (base `GraphTargetDialect.copyCoerce`).
    fn copy_coerce(
        &self,
        coerced_original: crate::graph::item_arena::ItemId,
        new_value: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        use crate::flash::abc::avm2::model::avm2_item::Avm2Item;
        use crate::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;
        use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;

        enum Rewrap {
            Convert(
                Option<
                    std::rc::Rc<
                        crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction,
                    >,
                >,
                Option<
                    std::rc::Rc<
                        crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction,
                    >,
                >,
                crate::graph::item_arena::ItemId,
            ),
            Coerce(
                Option<
                    std::rc::Rc<
                        crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction,
                    >,
                >,
                Option<
                    std::rc::Rc<
                        crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction,
                    >,
                >,
                crate::graph::item_arena::ItemId,
            ),
        }
        let rewrap = crate::graph::item_arena::with_item(coerced_original, |item| {
            if let Some(convert) = item.as_any().downcast_ref::<ConvertAvm2Item>() {
                Some(Rewrap::Convert(
                    convert.typed_instruction(),
                    convert.typed_line_start(),
                    convert.type_item,
                ))
            } else {
                item.as_any()
                    .downcast_ref::<CoerceAvm2Item>()
                    .map(|coerce| {
                        Rewrap::Coerce(
                            coerce.typed_instruction(),
                            coerce.typed_line_start(),
                            coerce.type_obj,
                        )
                    })
            }
        })
        .flatten();
        match rewrap {
            Some(Rewrap::Convert(instruction, line_start, type_item)) => {
                crate::graph::item_arena::alloc_current(Box::new(ConvertAvm2Item::new(
                    instruction,
                    line_start,
                    new_value,
                    type_item,
                )))
            }
            Some(Rewrap::Coerce(instruction, line_start, type_obj)) => {
                crate::graph::item_arena::alloc_current(Box::new(CoerceAvm2Item::new(
                    instruction,
                    line_start,
                    new_value,
                    type_obj,
                )))
            }
            None => new_value,
        }
    }
}
