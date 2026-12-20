// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.SourceGenerator`: the
//! low-level code-generation interface. Java overloads on the
//! item type become one method per item kind here
//! (`generate_push`, ...); Java's mutable `localData` parameter
//! is `&mut` and the generator itself is `&mut self`.

use std::rc::Rc;

use crate::flash::source_generator_local_data::SourceGeneratorLocalData;
use crate::graph::compilation_exception::CompilationException;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::comma_expression_item::CommaExpressionItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::dowhile_item::DoWhileItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::for_item::ForItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::swap_item::SwapItem;
use crate::graph::model::switch_item::SwitchItem;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::model::while_item::WhileItem;
use crate::graph::type_item::TypeItem;

/// Generated source items (Java `List<GraphSourceItem>`).
pub type GeneratedSource = Vec<Rc<dyn GraphSourceItem>>;

/// Low-level source generator (Java `SourceGenerator`).
pub trait SourceGenerator {
    /// Generates source for a push (Java `generate(PushItem)`).
    fn generate_push(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &PushItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a pop (Java `generate(PopItem)`).
    fn generate_pop(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &PopItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a true literal (Java
    /// `generate(TrueItem)`).
    fn generate_true(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &TrueItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a false literal (Java
    /// `generate(FalseItem)`).
    fn generate_false(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &FalseItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a logical AND (Java
    /// `generate(AndItem)`).
    fn generate_and(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &crate::graph::model::and_or_items::AndItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a logical OR (Java
    /// `generate(OrItem)`).
    fn generate_or(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &crate::graph::model::and_or_items::OrItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for an if (Java `generate(IfItem)`).
    fn generate_if(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &IfItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a ternary (Java
    /// `generate(TernarOpItem)`).
    fn generate_ternar(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &TernarOpItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a while loop (Java
    /// `generate(WhileItem)`).
    fn generate_while(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &WhileItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a do-while loop (Java
    /// `generate(DoWhileItem)`).
    fn generate_do_while(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &DoWhileItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a for loop (Java
    /// `generate(ForItem)`).
    fn generate_for(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &ForItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a switch (Java
    /// `generate(SwitchItem)`).
    fn generate_switch(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &SwitchItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a logical NOT (Java
    /// `generate(NotItem)`).
    fn generate_not(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &NotItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a duplicate (Java
    /// `generate(DuplicateItem)`).
    fn generate_duplicate(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &DuplicateItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a break (Java `generate(BreakItem)`).
    fn generate_break(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &BreakItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a continue (Java
    /// `generate(ContinueItem)`).
    fn generate_continue(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &ContinueItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a command list (Java
    /// `generate(List<GraphTargetItem>)`).
    fn generate_commands(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        commands: &[Box<dyn GraphTargetItem>],
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a comma expression (Java
    /// `generate(CommaExpressionItem, boolean)`).
    fn generate_comma(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &CommaExpressionItem,
        with_return_value: bool,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a type item (Java
    /// `generate(TypeItem)`).
    fn generate_type(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &TypeItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates source for a swap (Java `generate(SwapItem)`).
    fn generate_swap(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &SwapItem,
    ) -> Result<GeneratedSource, CompilationException>;

    /// Generates a discard-value sequence for an item (Java
    /// `generateDiscardValue`).
    fn generate_discard_value(
        &mut self,
        local_data: &mut SourceGeneratorLocalData,
        item: &dyn GraphTargetItem,
    ) -> Result<GeneratedSource, CompilationException>;
}
