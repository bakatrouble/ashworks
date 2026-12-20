// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared (`Rc`-held) graph target item carrier.
//!
//! Java items are references: pushing an existing item
//! onto the translate stack aliases it. This carrier
//! wraps the `Rc` already stored for wrapped values
//! (`TargetBase.value`) and delegates every trait
//! operation to the pointee (`as_any` forwards, so
//! downcasts keep working); `clone_box` is shallow.
//!
//! Mutation goes copy-on-write, mirroring
//! `TargetBase::value_mut`: while the `Rc` is unique
//! the pointee mutates in place; when shared, a
//! materialized clone (`spare`) takes over mutations
//! for this carrier only.

use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;

/// `Rc`-shared item carrier (see module doc).
pub struct SharedItem {
    inner: Rc<dyn GraphTargetItem>,
    spare: Option<Box<dyn GraphTargetItem>>,
}

impl SharedItem {
    /// Wraps an already-`Rc`-shared item, flattening
    /// carrier-of-carrier chains (each wrap would
    /// otherwise add a delegation level).
    #[must_use]
    pub fn new(inner: Rc<dyn GraphTargetItem>) -> Self {
        if let Some(flat) = inner.shared_inner_rc() {
            return Self {
                inner: flat,
                spare: None,
            };
        }
        Self { inner, spare: None }
    }

    /// The effective item (materialized spare when a
    /// mutation diverged this carrier, else the pointee).
    fn effective(&self) -> &(dyn GraphTargetItem + 'static) {
        if let Some(spare) = self.spare.as_deref() {
            spare
        } else {
            &*self.inner
        }
    }

    /// Mutable effective item (copy-on-write; see module doc).
    #[expect(
        clippy::expect_used,
        reason = "unique Rc or spare present by construction (see above)"
    )]
    fn effective_mut(&mut self) -> &mut (dyn GraphTargetItem + 'static) {
        if self.spare.is_none() && Rc::get_mut(&mut self.inner).is_none() {
            self.spare = Some(self.inner.clone_box());
        }
        if let Some(spare) = self.spare.as_mut() {
            return &mut **spare;
        }
        Rc::get_mut(&mut self.inner).expect("unique or spare present")
    }
}

impl Clone for SharedItem {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            spare: self.spare.as_ref().map(|spare| spare.clone_box()),
        }
    }
}

impl std::fmt::Debug for SharedItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharedItem")
            .field("inner", &self.inner)
            .field("spare", &self.spare)
            .finish()
    }
}

impl GraphTargetItem for SharedItem {
    fn is_shared_carrier(&self) -> bool {
        true
    }

    fn shared_inner_rc(&self) -> Option<Rc<dyn GraphTargetItem>> {
        if self.spare.is_none() {
            Some(self.inner.clone())
        } else {
            None
        }
    }

    fn as_any(&self) -> &dyn Any {
        self.effective().as_any()
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self.effective_mut().as_any_mut()
    }

    fn base(&self) -> &TargetBase {
        self.effective().base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.effective_mut().base_mut()
    }

    fn append_to(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        self.effective().append_to(writer, local_data);
    }

    fn has_return_value(&self) -> bool {
        self.effective().has_return_value()
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        self.effective().return_type()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        if self.spare.is_some() {
            self.effective().clone_box()
        } else {
            Box::new(Self {
                inner: self.inner.clone(),
                spare: None,
            })
        }
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        self.effective().get_through_not_compilable()
    }

    fn has_side_effect(&self) -> bool {
        self.effective().has_side_effect()
    }

    fn get_first_part(&self) -> Option<crate::graph::graph_part::GraphPartRef> {
        self.effective().get_first_part()
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        self.effective().item_equals(other)
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        self.effective().value_equals(other)
    }

    fn get_precedence(&self) -> i32 {
        self.effective().get_precedence()
    }

    fn is_empty(&self) -> bool {
        self.effective().is_empty()
    }

    fn is_compile_time(&self) -> bool {
        self.effective().is_compile_time()
    }

    fn is_converted_compile_time(&self) -> bool {
        self.effective().is_converted_compile_time()
    }

    fn get_src(&self) -> Option<Rc<dyn crate::graph::graph_source_item::GraphSourceItem>> {
        self.effective().get_src()
    }

    fn get_line_start_item(
        &self,
    ) -> Option<Rc<dyn crate::graph::graph_source_item::GraphSourceItem>> {
        self.effective().get_line_start_item()
    }

    fn get_pos(&self) -> i32 {
        self.effective().get_pos()
    }

    fn set_pos(&mut self, pos: i32) {
        self.effective_mut().set_pos(pos);
    }

    fn get_more_src(
        &mut self,
    ) -> &mut Vec<crate::graph::graph_source_item_pos::GraphSourceItemPos> {
        self.effective_mut().get_more_src()
    }

    fn get_needed_sources(&self) -> Vec<crate::graph::graph_source_item_pos::GraphSourceItemPos> {
        self.effective().get_needed_sources()
    }

    fn needs_semicolon(&self) -> bool {
        self.effective().needs_semicolon()
    }

    fn needs_new_line(&self) -> bool {
        self.effective().needs_new_line()
    }

    fn handles_new_line(&self) -> bool {
        self.effective().handles_new_line()
    }

    fn has_single_new_line_around(&self) -> bool {
        self.effective().has_single_new_line_around()
    }

    fn is_variable_computed(&self) -> bool {
        self.effective().is_variable_computed()
    }

    fn get_result(&self) -> Option<EcmaValue> {
        self.effective().get_result()
    }

    fn get_result_as_boolean(&self) -> bool {
        self.effective().get_result_as_boolean()
    }

    fn get_result_as_string(&self) -> String {
        self.effective().get_result_as_string()
    }

    fn get_as_long(&self) -> i64 {
        self.effective().get_as_long()
    }

    fn get_line(&self) -> i32 {
        self.effective().get_line()
    }

    fn get_file(&self) -> Option<String> {
        self.effective().get_file()
    }

    fn visit_children(
        &self,
        visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
    ) {
        self.effective().visit_children(visitor);
    }

    fn visit_children_no_block(
        &self,
        visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
    ) {
        self.effective().visit_children_no_block(visitor);
    }

    fn get_not_coerced(&self) -> Box<dyn GraphTargetItem> {
        self.effective().get_not_coerced()
    }

    fn get_not_coerced_no_dup(&self) -> Box<dyn GraphTargetItem> {
        self.effective().get_not_coerced_no_dup()
    }

    fn get_through_register(&self) -> Box<dyn GraphTargetItem> {
        self.effective().get_through_register()
    }

    fn get_through_duplicate(&self) -> Box<dyn GraphTargetItem> {
        self.effective().get_through_duplicate()
    }

    fn append_no_parenthesis(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        self.effective().append_no_parenthesis(writer, local_data);
    }

    fn append_try(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        self.effective().append_try(writer, local_data);
    }

    fn append_try_coerce(
        &self,
        writer: &mut GraphTextWriter,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) {
        self.effective()
            .append_try_coerce(writer, local_data, implicit_coerce, no_parenthesis);
    }

    fn append_try_with(
        &self,
        writer: &mut GraphTextWriter,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) {
        self.effective()
            .append_try_with(writer, local_data, implicit_coerce, no_parenthesis);
    }

    fn to_string_with(
        &self,
        writer: &mut GraphTextWriter,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) {
        self.effective()
            .to_string_with(writer, local_data, implicit_coerce, no_parenthesis);
    }

    fn to_string_entry(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        self.effective().to_string_entry(writer, local_data);
    }

    fn to_string_boolean(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        self.effective().to_string_boolean(writer, local_data);
    }

    fn to_source(
        &self,
        local_data: &mut crate::flash::source_generator_local_data::SourceGeneratorLocalData,
        generator: &mut dyn crate::graph::source_generator::SourceGenerator,
    ) -> Result<
        Vec<Rc<dyn crate::graph::graph_source_item::GraphSourceItem>>,
        crate::graph::compilation_exception::CompilationException,
    > {
        self.effective().to_source(local_data, generator)
    }

    fn to_source_binary(
        &self,
        op: &dyn crate::graph::model::binary_op::BinaryOp,
        action: Rc<dyn crate::graph::graph_source_item::GraphSourceItem>,
    ) -> Vec<Rc<dyn crate::graph::graph_source_item::GraphSourceItem>> {
        self.effective().to_source_binary(op, action)
    }

    fn invert(
        &self,
        src: Option<Rc<dyn crate::graph::graph_source_item::GraphSourceItem>>,
    ) -> Box<dyn GraphTargetItem> {
        self.effective().invert(src)
    }

    fn simplify(&self, implicit_coerce: &str) -> Box<dyn GraphTargetItem> {
        self.effective().simplify(implicit_coerce)
    }

    fn visit_recursively(
        &self,
        visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
    ) {
        self.effective().visit_recursively(visitor);
    }

    fn visit_recursively_no_block(
        &self,
        visitor: &mut dyn crate::graph::graph_target_recursive_visitor_interface::GraphTargetRecursiveVisitorInterface,
    ) {
        self.effective().visit_recursively_no_block(visitor);
    }

    fn get_all_sub_items(&self) -> Vec<Box<dyn GraphTargetItem>> {
        self.effective().get_all_sub_items()
    }

    fn get_all_sub_items_recursively(&self) -> Vec<Box<dyn GraphTargetItem>> {
        self.effective().get_all_sub_items_recursively()
    }

    fn to_source_ignore_return_value(
        &self,
        local_data: &mut crate::flash::source_generator_local_data::SourceGeneratorLocalData,
        generator: &mut dyn crate::graph::source_generator::SourceGenerator,
    ) -> Result<
        Vec<Rc<dyn crate::graph::graph_source_item::GraphSourceItem>>,
        crate::graph::compilation_exception::CompilationException,
    > {
        self.effective()
            .to_source_ignore_return_value(local_data, generator)
    }
}

impl SimpleValue for SharedItem {
    fn is_simple_value(&self) -> bool {
        self.effective().is_simple_value()
    }
}
