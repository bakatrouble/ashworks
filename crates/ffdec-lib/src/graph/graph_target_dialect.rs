// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.GraphTargetDialect`.
//!
//! Java: abstract high-level-language dialect (AS2 / AS3
//! implementations in `flash/action` and `flash/abc/avm2`).
//! `copyCoerce` has the Java default body (identity).

use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalData;

/// Dialect — high level language type (Java `GraphTargetDialect`).
pub trait GraphTargetDialect {
    /// Identifier of the dialect (Java `getName()`).
    fn get_name(&self) -> String;

    /// Conversion of an ECMA value back to a graph target item
    /// (Java `valToItem(Object)`).
    fn val_to_item(&self, value: &EcmaValue) -> Box<dyn GraphTargetItem>;

    /// Whether multilevel breaks are allowed (Java
    /// `doesAllowMultilevelBreaks()`).
    fn does_allow_multilevel_breaks(&self) -> bool;

    /// Token-tree temporary declaration (Java
    /// `writeTemporaryDeclaration`); transitional default
    /// renders the writer form into one literal.
    fn temporary_declaration_tokens(
        &self,
        local_data: &LocalData,
        suffix: &str,
        temp_index: i32,
        value: &dyn GraphTargetItem,
    ) -> crate::graph::item_tokens::ItemTokens {
        let mut writer = GraphTextWriter::new();
        self.write_temporary_declaration(&mut writer, local_data, suffix, temp_index, value);
        crate::graph::item_tokens::ItemTokens::literal_as3(writer.as_str())
    }

    /// Prints a temporary declaration (Java
    /// `writeTemporaryDeclaration`).
    fn write_temporary_declaration(
        &self,
        writer: &mut GraphTextWriter,
        local_data: &LocalData,
        suffix: &str,
        temp_index: i32,
        value: &dyn GraphTargetItem,
    );

    /// Copy coerce value (Java `copyCoerce` default: identity).
    fn copy_coerce(
        &self,
        _coerced_original: &dyn GraphTargetItem,
        new_value: Box<dyn GraphTargetItem>,
    ) -> Box<dyn GraphTargetItem> {
        new_value
    }
}

/// Shared dialect reference (Java `GraphTargetDialect` object).
pub type DialectRef = Rc<dyn GraphTargetDialect>;
