// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.MarkItem`: a marker item
//! printed as a `// decompiler mark:<mark>` comment.

use crate::flash::app_resources;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Special item for marking a position (Java `MarkItem`).
#[derive(Debug, Clone)]
pub struct MarkItem {
    base: TargetBase,
    mark: String,
}

impl MarkItem {
    /// Constructs a mark item (Java constructor).
    pub fn new(mark: impl Into<String>) -> Self {
        Self {
            base: TargetBase::new(None, None, None, NOPRECEDENCE, None),
            mark: mark.into(),
        }
    }

    /// The mark string (Java `getMark()`).
    #[must_use]
    pub fn get_mark(&self) -> &str {
        &self.mark
    }
}

impl SimpleValue for MarkItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl GraphTargetItem for MarkItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn std::any::Any {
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

    fn append_to(&self, writer: &mut GraphTextWriter, _local_data: &LocalData) {
        writer.append("// ");
        writer.append(&app_resources::translate("decompilerMark"));
        writer.append(":");
        writer.append(&self.mark);
    }

    fn is_empty(&self) -> bool {
        true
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
