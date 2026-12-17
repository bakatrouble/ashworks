// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.graph.AVM2GraphTargetDialect`.
//!
//! `val_to_item` arms for numbers/strings/null/undefined and
//! `copy_coerce` land with the AVM2 model-items slice
//! (`DoubleValueAVM2Item` etc. not yet ported; the port's
//! `EcmaValue` has no int/long/double distinction — see the
//! file map). The temporary-declaration writer always
//! appends the value (port trait has no null value).

use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::any_item::AnyItem;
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

    fn val_to_item(&self, value: &EcmaValue) -> Box<dyn GraphTargetItem> {
        match value {
            EcmaValue::Bool(true) => Box::new(TrueItem::new(Some(Self::dialect_ref()), None, None)),
            EcmaValue::Bool(false) => {
                Box::new(FalseItem::new(Some(Self::dialect_ref()), None, None))
            }
            // TODO(model slice): StringAVM2Item / IntegerValueAVM2Item /
            // DoubleValueAVM2Item / NullAVM2Item / UndefinedAVM2Item.
            EcmaValue::Undefined | EcmaValue::Null | EcmaValue::Number(_) | EcmaValue::Str(_) => {
                Box::new(AnyItem::new())
            }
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
