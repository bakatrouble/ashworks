// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.ParenthesisItem`.

use genco::quote;
use std::any::Any;
use std::rc::Rc;

use crate::flash::source_generator_local_data::SourceGeneratorLocalData;
use crate::graph::compilation_exception::CompilationException;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::source_generator::SourceGenerator;

/// Parenthesis item (Java `ParenthesisItem`); the wrapped value
/// lives in `TargetBase.value` (Java `super(..., value)`).
#[derive(Debug, Clone)]
pub struct ParenthesisItem {
    base: TargetBase,
}

impl ParenthesisItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        value: Box<dyn GraphTargetItem>,
    ) -> Self {
        Self {
            base: TargetBase::new(
                dialect,
                src,
                line_start_ins,
                PRECEDENCE_PRIMARY,
                Some(Rc::from(value)),
            ),
        }
    }

    /// The wrapped value (Java `value` field).
    #[must_use]
    pub fn value(&self) -> Option<&dyn GraphTargetItem> {
        self.base.value.as_deref()
    }
}

impl SimpleValue for ParenthesisItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl ParenthesisItem {
    fn tokens_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        local_data: &LocalData,
    ) -> genco::Tokens<L> {
        let inner = self.tokens_no_parenthesis_in::<L>(local_data);
        quote!(($inner))
    }

    fn tokens_no_parenthesis_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        local_data: &LocalData,
    ) -> genco::Tokens<L> {
        // Java: value.toString(localData).
        match &self.base.value {
            Some(value) => value
                .tokens_try_with(local_data, "", false)
                .into_lang::<L>(),
            None => genco::Tokens::<L>::new(),
        }
    }
}

impl GraphTargetItem for ParenthesisItem {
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

    fn tokens_no_parenthesis(&self, local_data: &LocalData) -> ItemTokens {
        crate::graph::item_tokens::shared_dispatch(
            crate::graph::item_tokens::shared_is_as3(self.base().dialect.as_deref(), local_data),
            || self.tokens_no_parenthesis_in::<genco_lang_as3::As3>(local_data),
            || self.tokens_no_parenthesis_in::<genco_lang_as2::As2>(local_data),
        )
    }

    fn to_source(
        &self,
        local_data: &mut SourceGeneratorLocalData,
        generator: &mut dyn SourceGenerator,
    ) -> Result<Vec<Rc<dyn GraphSourceItem>>, CompilationException> {
        // Java: return value.toSource(localData, generator).
        match &self.base.value {
            Some(value) => value.to_source(local_data, generator),
            None => Ok(Vec::new()),
        }
    }

    fn has_return_value(&self) -> bool {
        self.base
            .value
            .as_ref()
            .is_some_and(|value| value.has_return_value())
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        // Java: return value.returnType().
        match &self.base.value {
            Some(value) => value.return_type(),
            None => self.clone_box(),
        }
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }
    // Java equals/hashCode are not overridden (identity).
}
