// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.graph.AVM2GraphTargetDialect`.
//!
//! `copy_coerce` arms for `ConvertAVM2Item`/`CoerceAVM2Item`
//! land with those model items. Numeric `val_to_item`:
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
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::GraphTargetItem;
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

    #[allow(
        clippy::float_cmp,
        reason = "Java distinguishes integral doubles by value"
    )]
    #[allow(
        clippy::cast_possible_truncation,
        reason = "range-checked against i32 bounds above"
    )]
    fn val_to_item(&self, value: &EcmaValue) -> Box<dyn GraphTargetItem> {
        match value {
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
        }
    }

    fn does_allow_multilevel_breaks(&self) -> bool {
        true
    }

    fn write_temporary_declaration(
        &self,
        writer: &mut GraphTextWriter,
        local_data: &LocalData,
        suffix: &str,
        temp_index: i32,
        value: &dyn GraphTargetItem,
    ) {
        writer.append("var ");
        writer.append("_temp");
        writer.append(suffix);
        writer.append("_");
        writer.append_int(temp_index);
        writer.append(":*");
        writer.append(" = ");
        value.append_try(writer, local_data);
    }

    // copy_coerce: ConvertAVM2Item/CoerceAVM2Item arms land
    // with the model slice; base identity until then.
}
