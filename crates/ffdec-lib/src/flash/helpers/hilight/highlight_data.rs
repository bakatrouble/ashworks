// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `HighlightData.java`
//! (`flash/helpers/hilight/HighlightData.java`).
//!
//! Plain-core note: Java highlight spans are
//! recorded by the highlighted writers for GUI
//! positioning; the port's plain text writer
//! drops spans (text kept, behavior-equal for
//! plain output — see its module doc). The data
//! itself is carried on items (`TargetBase`
//! `src_data`) because item printing mutates it
//! (`getSrcData().localName = ...`).

use crate::graph::dotted_chain::DottedChain;

use super::highlight_special_type::HighlightSpecialType;

/// Highlight metadata attached to a printed span
/// (Java `HighlightData` public fields).
#[derive(Debug, Clone, PartialEq)]
pub struct HighlightData {
    /// Declaration flag (Java `declaration`).
    pub declaration: bool,
    /// Declared type (Java `declaredType`).
    pub declared_type: Option<DottedChain>,
    /// Local name (Java `localName`).
    pub local_name: Option<String>,
    /// Special subtype (Java `subtype`).
    pub subtype: Option<HighlightSpecialType>,
    /// Special value (Java `specialValue`).
    pub special_value: Option<String>,
    /// Index (Java `index`).
    pub index: i64,
    /// Offset (Java `offset`).
    pub offset: i64,
    /// File offset (Java `fileOffset`, default -1).
    pub file_offset: i64,
    /// First line offset (Java `firstLineOffset`, default -1).
    pub first_line_offset: i64,
    /// Register index (Java `regIndex`, default -1).
    pub reg_index: i32,
    /// Namespace index (Java `namespaceIndex`, default -1).
    pub namespace_index: i32,
    /// Activation register index (Java `activationRegIndex`,
    /// default -1).
    pub activation_reg_index: i32,
    /// Static flag (Java `isStatic`).
    pub is_static: bool,
    /// Property type (Java `propertyType`).
    pub property_type: Option<String>,
    /// Property subtype (Java `propertySubType`).
    pub property_sub_type: Option<String>,
}

impl Default for HighlightData {
    fn default() -> Self {
        Self {
            declaration: false,
            declared_type: None,
            local_name: None,
            subtype: None,
            special_value: None,
            index: 0,
            offset: 0,
            file_offset: -1,
            first_line_offset: -1,
            reg_index: -1,
            namespace_index: -1,
            activation_reg_index: -1,
            is_static: false,
            property_type: None,
            property_sub_type: None,
        }
    }
}

impl HighlightData {
    /// Whether no field is set (Java `isEmpty`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.declaration
            && self.declared_type.is_none()
            && self.local_name.is_none()
            && self.subtype.is_none()
            && self.special_value.is_none()
            && self.index == 0
            && self.offset == 0
            && self.reg_index == -1
            && self.first_line_offset == -1
            && self.file_offset == -1
            && self.namespace_index == -1
            && self.property_type.is_none()
            && self.property_sub_type.is_none()
            && self.activation_reg_index == -1
    }

    /// Merges another datum's set fields over this
    /// one (Java `merge`: each field copied only
    /// when the source holds a non-default value).
    pub fn merge(&mut self, data: &Self) {
        self.merge_flags(data);
        self.merge_options(data);
        self.merge_numbers(data);
    }

    /// Merges boolean flag fields.
    fn merge_flags(&mut self, data: &Self) {
        if data.declaration {
            self.declaration = data.declaration;
        }
        if data.is_static {
            self.is_static = data.is_static;
        }
    }

    /// Merges optional fields.
    fn merge_options(&mut self, data: &Self) {
        if data.declared_type.is_some() {
            self.declared_type.clone_from(&data.declared_type);
        }
        if data.local_name.is_some() {
            self.local_name.clone_from(&data.local_name);
        }
        if data.subtype.is_some() {
            self.subtype = data.subtype;
        }
        if data.special_value.is_some() {
            self.special_value.clone_from(&data.special_value);
        }
        if data.property_type.is_some() {
            self.property_type.clone_from(&data.property_type);
        }
        if data.property_sub_type.is_some() {
            self.property_sub_type.clone_from(&data.property_sub_type);
        }
    }

    /// Merges numeric fields at their non-default values.
    fn merge_numbers(&mut self, data: &Self) {
        if data.index != 0 {
            self.index = data.index;
        }
        if data.offset != 0 {
            self.offset = data.offset;
        }
        if data.reg_index != -1 {
            self.reg_index = data.reg_index;
        }
        if data.first_line_offset != -1 {
            self.first_line_offset = data.first_line_offset;
        }
        if data.file_offset != -1 {
            self.file_offset = data.file_offset;
        }
        if data.namespace_index != -1 {
            self.namespace_index = data.namespace_index;
        }
        if data.activation_reg_index != -1 {
            self.activation_reg_index = data.activation_reg_index;
        }
    }
}
