// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphItem` dispatch (generated arms; see `mod.rs`).

use crate::flash::source_generator_local_data::SourceGeneratorLocalData;
use crate::graph::compilation_exception::CompilationException;
use crate::graph::graph_target_item::defaults;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::source_generator::SourceGenerator;

use super::GraphItem;

impl GraphItem {
    /// Java `to_source` dispatch.
    pub fn to_source(
        &self,
        local_data: &mut SourceGeneratorLocalData,
        generator: &mut dyn SourceGenerator,
    ) -> Result<Vec<SourceId>, CompilationException> {
        match self {
            Self::ParenthesisItem(b) => b.to_source(local_data, generator),
            Self::SharedItem(b) => b.to_source(local_data, generator),
            _ => Ok(Vec::new()),
        }
    }
    /// Java `to_source_ignore_return_value` dispatch.
    pub fn to_source_ignore_return_value(
        &self,
        self_id: ItemId,
        local_data: &mut SourceGeneratorLocalData,
        generator: &mut dyn SourceGenerator,
    ) -> Result<Vec<SourceId>, CompilationException> {
        match self {
            Self::SharedItem(b) => b.to_source_ignore_return_value(self_id, local_data, generator),
            _ => defaults::to_source_ignore_return_value(self_id, local_data, generator),
        }
    }
    /// Java `to_source_binary` dispatch.
    #[must_use]
    pub fn to_source_binary(&self, op: &dyn BinaryOp, action: SourceId) -> Vec<SourceId> {
        match self {
            Self::SharedItem(b) => b.to_source_binary(op, action),
            _ => Vec::new(),
        }
    }
}
