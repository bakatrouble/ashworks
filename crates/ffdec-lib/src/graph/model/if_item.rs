// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.IfItem`.
//! Formatting checks (`spaceBeforeParenthesesIfParentheses`,
//! `beginBlockOnNewLine`) deferred with `CodeFormatting`: the
//! else-branch separator below follows the Java else path
//! (single space) until formatting lands.

use genco::quote;
use std::any::Any;
use std::rc::Rc;

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::not_item::NotItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// If statement (Java `IfItem`).
#[derive(Debug)]
pub struct IfItem {
    base: TargetBase,
    /// Expression (Java `expression`).
    pub expression: Box<dyn GraphTargetItem>,
    /// On true (Java `onTrue`).
    pub on_true: Vec<Box<dyn GraphTargetItem>>,
    /// On false (Java `onFalse`).
    pub on_false: Vec<Box<dyn GraphTargetItem>>,
    /// Decision part (Java `decisionPart`).
    pub decision_part: Option<GraphPartRef>,
    /// On true part (Java `onTruePart`).
    pub on_true_part: Option<GraphPartRef>,
    /// On false part (Java `onFalsePart`).
    pub on_false_part: Option<GraphPartRef>,
}

impl Clone for IfItem {
    fn clone(&self) -> Self {
        Self {
            base: self.base.clone(),
            expression: self.expression.clone_box(),
            on_true: self.on_true.iter().map(|item| item.clone_box()).collect(),
            on_false: self.on_false.iter().map(|item| item.clone_box()).collect(),
            decision_part: self.decision_part.clone(),
            on_true_part: self.on_true_part.clone(),
            on_false_part: self.on_false_part.clone(),
        }
    }
}

impl IfItem {
    /// Constructs an if item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        expression: Box<dyn GraphTargetItem>,
        on_true: Vec<Box<dyn GraphTargetItem>>,
        on_false: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, NOPRECEDENCE, None),
            expression,
            on_true,
            on_false,
            decision_part: None,
            on_true_part: None,
            on_false_part: None,
        }
    }
}

impl SimpleValue for IfItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl Block for IfItem {
    fn get_subs(&self) -> Vec<Vec<Box<dyn GraphTargetItem>>> {
        vec![
            self.on_true.iter().map(|c| c.clone_box()).collect(),
            self.on_false.iter().map(|c| c.clone_box()).collect(),
        ]
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<Box<dyn GraphTargetItem>>> {
        vec![&mut self.on_true, &mut self.on_false]
    }

    fn get_subs_ref(&self) -> Vec<&Vec<Box<dyn GraphTargetItem>>> {
        vec![&self.on_true, &self.on_false]
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        let mut ret = collect_continues(&self.on_true);
        ret.extend(collect_continues(&self.on_false));
        ret
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        let mut ret = collect_breaks(&self.on_true);
        ret.extend(collect_breaks(&self.on_false));
        ret
    }
}

impl IfItem {
    #[expect(
        clippy::type_complexity,
        reason = "branch-selection tuple mirrors Java expr/ifBranch/elseBranch locals"
    )]
    fn tokens_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        local_data: &LocalData,
    ) -> genco::Tokens<L> {
        // Java branch selection (ported as written).
        let inverted = if self.on_true.is_empty() && !self.on_false.is_empty() {
            Some(self.expression.invert(None))
        } else {
            None
        };
        let original = if self.on_true.is_empty() && self.on_false.is_empty() {
            self.expression
                .as_any()
                .downcast_ref::<NotItem>()
                .and_then(NotItem::get_original)
                .map(super::super::graph_target_item::GraphTargetItem::clone_box)
        } else {
            None
        };
        let (expr_ref, if_branch, else_branch): (
            &dyn GraphTargetItem,
            &[Box<dyn GraphTargetItem>],
            &[Box<dyn GraphTargetItem>],
        ) = if let Some(inverted) = &inverted {
            (inverted.as_ref(), &self.on_false, &self.on_true)
        } else if let Some(original) = &original {
            (original.as_ref(), &self.on_true, &self.on_false)
        } else {
            (self.expression.as_ref(), &self.on_true, &self.on_false)
        };
        // Java IfItem: expr.toStringBoolean.
        let cond = expr_ref.tokens_bool(local_data).into_lang::<L>();
        let if_block =
            crate::graph::graph_target_item::block_tokens(local_data, if_branch, Some(expr_ref))
                .into_lang::<L>();
        let else_toks: Option<genco::Tokens<L>> = if else_branch.is_empty() {
            None
        } else if else_branch.len() == 1
            && else_branch[0].as_any().downcast_ref::<IfItem>().is_some()
        {
            let nested = crate::graph::graph_target_item::semicoloned_tokens(
                else_branch[0].as_ref(),
                local_data,
            )
            .into_lang::<L>();
            Some(quote!(else $nested))
        } else {
            let else_block = crate::graph::graph_target_item::block_tokens(
                local_data,
                else_branch,
                Some(expr_ref),
            )
            .into_lang::<L>();
            Some(quote!(else $else_block))
        };
        quote!(if ($cond) $if_block $else_toks)
    }
}

impl GraphTargetItem for IfItem {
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

    fn is_compile_time(&self) -> bool {
        self.expression.is_compile_time()
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.expression.as_ref());
        visitor.visit_all(&self.on_true);
        visitor.visit_all(&self.on_false);
    }

    fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.expression.as_ref());
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        crate::graph::item_tokens::shared_dispatch(
            crate::graph::item_tokens::shared_is_as3(self.base().dialect.as_deref(), local_data),
            || self.tokens_in::<genco_lang_as3::As3>(local_data),
            || self.tokens_in::<genco_lang_as2::As2>(local_data),
        )
    }

    fn needs_semicolon(&self) -> bool {
        false
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }
}
