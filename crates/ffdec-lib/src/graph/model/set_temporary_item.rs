// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.SetTemporaryItem`: set temporary item.

use genco::quote;
use std::any::Any;
use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::has_temp_index::HasTempIndex;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;

/// Whether the suffix is shown when printing (Java
/// `SHOW_SUFFIX = false`).
const SHOW_SUFFIX: bool = false;

/// SetTemporaryItem (Java `SetTemporaryItem`).
#[derive(Debug, Clone)]
pub struct SetTemporaryItem {
    base: TargetBase,
    /// Temporary index (Java `tempIndex`).
    pub temp_index: i32,
    /// Declaration (Java `declaration`).
    pub declaration: bool,
    /// Reference count (Java `refCount`).
    pub ref_count: i32,
    suffix: String,
}

impl SetTemporaryItem {
    /// Constructs the item (Java constructor; value stored in the
    /// base `value` field as in Java `super(..., value)`).
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        value: Box<dyn GraphTargetItem>,
        temp_index: i32,
        suffix: impl Into<String>,
        ref_count: i32,
    ) -> Self {
        Self {
            base: TargetBase::new(
                dialect,
                src,
                line_start_ins,
                crate::graph::graph_target_item::PRECEDENCE_ASSIGNMENT,
                Some(Rc::from(value)),
            ),
            temp_index,
            declaration: false,
            ref_count,
            suffix: suffix.into(),
        }
    }

    /// The wrapped value (Java `value` field).
    #[must_use]
    pub fn value(&self) -> Option<&dyn GraphTargetItem> {
        self.base.value.as_deref()
    }

    /// Suffix (Java `getSuffix()`).
    #[must_use]
    pub fn suffix(&self) -> &str {
        &self.suffix
    }
}

impl HasTempIndex for SetTemporaryItem {
    fn get_temp_index(&self) -> i32 {
        self.temp_index
    }
}

impl SimpleValue for SetTemporaryItem {
    fn is_simple_value(&self) -> bool {
        // Java: value is SimpleValue && value.isSimpleValue()
        self.value()
            .is_some_and(super::super::simple_value::SimpleValue::is_simple_value)
    }
}

impl SetTemporaryItem {
    fn tokens_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        local_data: &LocalData,
    ) -> genco::Tokens<L> {
        if let Some(value) = self.value() {
            let val =
                crate::graph::model::has_temp_index::unwrap_temp_chain(value, self.temp_index);
            if self.declaration {
                if let Some(dialect) = &self.base.dialect {
                    let suffix = if SHOW_SUFFIX { self.suffix() } else { "" };
                    return dialect
                        .temporary_declaration_tokens(local_data, suffix, self.temp_index, val)
                        .into_lang::<L>();
                }
                return genco::Tokens::<L>::new();
            }
        }
        let suffix_toks: Option<genco::Tokens<L>> = if SHOW_SUFFIX {
            // Single interpolation is the StaticLiteral ->
            // Tokens<L> conversion (no generic literal ctor).
            Some(quote!($(self.suffix())))
        } else {
            None
        };
        let value_toks: Option<genco::Tokens<L>> = self.value().map(|value| {
            value
                .tokens_try_with(local_data, "", false)
                .into_lang::<L>()
        });
        quote!(_temp$(suffix_toks)_$(self.temp_index.to_string()) = $value_toks)
    }
}

impl GraphTargetItem for SetTemporaryItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        crate::graph::item_tokens::shared_dispatch(
            crate::graph::item_tokens::shared_is_as3(self.base().dialect.as_deref(), local_data),
            || self.tokens_in::<genco_lang_as3::As3>(local_data),
            || self.tokens_in::<genco_lang_as2::As2>(local_data),
        )
    }

    fn is_compile_time(&self) -> bool {
        self.value()
            .is_some_and(super::super::graph_target_item::GraphTargetItem::is_compile_time)
    }

    fn is_variable_computed(&self) -> bool {
        self.value()
            .is_some_and(super::super::graph_target_item::GraphTargetItem::is_variable_computed)
    }

    fn has_side_effect(&self) -> bool {
        self.value()
            .is_some_and(super::super::graph_target_item::GraphTargetItem::has_side_effect)
    }

    fn get_result(&self) -> Option<crate::flash::EcmaValue> {
        self.value()
            .and_then(super::super::graph_target_item::GraphTargetItem::get_result)
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        self.value().map_or_else(
            crate::graph::type_item::TypeItem::unbounded_boxed,
            |value| value.return_type(),
        )
    }

    fn get_not_coerced(&self) -> Box<dyn GraphTargetItem> {
        self.value()
            .map_or_else(|| self.clone_box(), |value| value.get_not_coerced())
    }

    fn get_not_coerced_no_dup(&self) -> Box<dyn GraphTargetItem> {
        self.clone_box()
    }

    fn get_through_register(&self) -> Box<dyn GraphTargetItem> {
        self.value()
            .map_or_else(|| self.clone_box(), |value| value.get_through_register())
    }

    fn get_through_duplicate(&self) -> Box<dyn GraphTargetItem> {
        self.value()
            .map_or_else(|| self.clone_box(), |value| value.get_through_duplicate())
    }

    fn simplify(&self, _implicit_coerce: &str) -> Box<dyn GraphTargetItem> {
        // Java simplify() returns this.
        self.clone_box()
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }
}
