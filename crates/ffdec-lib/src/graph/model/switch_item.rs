// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.SwitchItem`.
//! The disabled last-default-skip block in Java is commented out
//! there and not ported. Formatting-space check deferred with
//! `CodeFormatting`.

use genco::quote;
use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::loop_::LoopRef;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::default_item::DefaultItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::loop_item::{LoopItem, LoopItemBase};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Switch statement (Java `SwitchItem`).
#[derive(Debug)]
pub struct SwitchItem {
    loop_base: LoopItemBase,
    /// Switched object (Java `switchedObject`).
    pub switched_object: Box<dyn GraphTargetItem>,
    /// Case values (Java `caseValues`).
    pub case_values: Vec<Box<dyn GraphTargetItem>>,
    /// Case commands (Java `caseCommands`).
    pub case_commands: Vec<Vec<Box<dyn GraphTargetItem>>>,
    /// Values mapping (Java `valuesMapping`).
    pub values_mapping: Vec<i32>,
    /// Additional default position (Java
    /// `additionalDefaultPosition`).
    pub additional_default_position: i32,
    /// Additional default values, not printed (Java
    /// `additionalDefaultValues`).
    pub additional_default_values: Vec<Box<dyn GraphTargetItem>>,
    label_used: Cell<bool>,
}

impl Clone for SwitchItem {
    fn clone(&self) -> Self {
        Self {
            loop_base: self.loop_base.clone(),
            switched_object: self.switched_object.clone_box(),
            case_values: self
                .case_values
                .iter()
                .map(|item| item.clone_box())
                .collect(),
            case_commands: self
                .case_commands
                .iter()
                .map(|commands| commands.iter().map(|item| item.clone_box()).collect())
                .collect(),
            values_mapping: self.values_mapping.clone(),
            additional_default_position: self.additional_default_position,
            additional_default_values: self
                .additional_default_values
                .iter()
                .map(|item| item.clone_box())
                .collect(),
            label_used: std::cell::Cell::new(self.label_used.get()),
        }
    }
}

impl SwitchItem {
    /// Constructs a switch item (Java constructor).
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the 8-argument Java SwitchItem constructor"
    )]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        loop_: LoopRef,
        switched_object: Box<dyn GraphTargetItem>,
        case_values: Vec<Box<dyn GraphTargetItem>>,
        case_commands: Vec<Vec<Box<dyn GraphTargetItem>>>,
        values_mapping: Vec<i32>,
    ) -> Self {
        Self {
            loop_base: LoopItemBase::new(dialect, instruction, line_start_ins, loop_),
            switched_object,
            case_values,
            case_commands,
            values_mapping,
            additional_default_position: -1,
            additional_default_values: Vec::new(),
            label_used: Cell::new(false),
        }
    }

    /// Shared loop state.
    pub fn loop_base(&self) -> &LoopItemBase {
        &self.loop_base
    }

    /// Whether the loop label was used (Java `labelUsed` flag).
    #[must_use]
    pub fn label_used(&self) -> bool {
        self.label_used.get()
    }

    /// Removes the value at `index` (Java `removeValue`, ported as
    /// written; indexes panic out of bounds as in Java).
    #[expect(
        clippy::expect_used,
        reason = "case indexes in valuesMapping are non-negative by construction; Java throws on invalid state"
    )]
    pub fn remove_value(&mut self, index: usize) {
        let m = self.values_mapping[index];
        self.case_values.remove(index);
        self.values_mapping.remove(index);
        for value in &self.values_mapping {
            if *value == m {
                return;
            }
        }
        let m_usize = usize::try_from(m).expect("values mapping case index");
        self.case_commands.remove(m_usize);
        for value in &mut self.values_mapping {
            if *value > m {
                *value -= 1;
            }
        }
    }
}

impl SimpleValue for SwitchItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl LoopItem for SwitchItem {
    fn loop_ref(&self) -> &LoopRef {
        &self.loop_base.loop_
    }

    fn has_base_body(&self) -> bool {
        false
    }

    fn get_base_body_commands(&self) -> Option<Vec<Box<dyn GraphTargetItem>>> {
        None
    }
}

impl Block for SwitchItem {
    fn get_subs(&self) -> Vec<Vec<Box<dyn GraphTargetItem>>> {
        self.case_commands
            .iter()
            .map(|commands| commands.iter().map(|c| c.clone_box()).collect())
            .collect()
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<Box<dyn GraphTargetItem>>> {
        self.case_commands.iter_mut().collect()
    }

    fn get_subs_ref(&self) -> Vec<&Vec<Box<dyn GraphTargetItem>>> {
        self.case_commands.iter().collect()
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        let mut ret = Vec::new();
        for commands in &self.case_commands {
            ret.extend(collect_continues(commands));
        }
        ret
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        let mut ret = Vec::new();
        for commands in &self.case_commands {
            ret.extend(collect_breaks(commands));
        }
        ret
    }
}

impl SwitchItem {
    fn tokens_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        local_data: &LocalData,
    ) -> genco::Tokens<L> {
        let label_toks: Option<genco::Tokens<L>> = if self.label_used.get() {
            Some(quote!(loop$(self.loop_base.loop_id().to_string()):))
        } else {
            None
        };
        let object_toks = self.switched_object.tokens(local_data).into_lang::<L>();
        let mut cases: Vec<genco::Tokens<L>> = Vec::new();
        for (index, commands) in self.case_commands.iter().enumerate() {
            let mut labels: Vec<genco::Tokens<L>> = Vec::new();
            for (k, mapped) in self.values_mapping.iter().enumerate() {
                if *mapped == i32::try_from(index).unwrap_or(-1) {
                    let value = self.case_values[k].tokens(local_data).into_lang::<L>();
                    if self.case_values[k]
                        .as_any()
                        .downcast_ref::<DefaultItem>()
                        .is_some()
                    {
                        labels.push(quote!($value:));
                    } else {
                        labels.push(quote!(case $value:));
                    }
                }
            }
            let body_cmds: Vec<genco::Tokens<L>> = commands
                .iter()
                .filter(|command| !command.is_empty())
                .map(|command| {
                    crate::graph::graph_target_item::semicoloned_tokens(
                        command.as_ref(),
                        local_data,
                    )
                    .into_lang::<L>()
                })
                .collect();
            // Per-iteration break: loop iterations share one template row.
            cases.push(quote! {
                $(for label in labels => $label $['\r'])
                    $(for cmd in body_cmds => $cmd $['\r'])
            });
        }
        quote! {
            $label_toks
            switch ($object_toks) {
                $(for case in cases => $case)
            }
        }
    }
}

impl GraphTargetItem for SwitchItem {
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
        self.loop_base.base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.loop_base.base_mut()
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.switched_object.as_ref());
        visitor.visit_all(&self.case_values);
        for commands in &self.case_commands {
            visitor.visit_all(commands);
        }
    }

    fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.switched_object.as_ref());
        visitor.visit_all(&self.case_values);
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
