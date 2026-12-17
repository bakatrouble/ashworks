// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.ContinueItem`.
//! `label_required` mutation via `Cell<bool>` (see `BreakItem`).

use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Continue statement (Java `ContinueItem`).
#[derive(Debug, Clone)]
pub struct ContinueItem {
    base: TargetBase,
    /// Loop id (Java `loopId`).
    pub loop_id: i64,
    label_required: Cell<bool>,
}

impl ContinueItem {
    /// Constructs a continue item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        loop_id: i64,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, NOPRECEDENCE, None),
            loop_id,
            label_required: Cell::new(false),
        }
    }

    /// Whether a label is required (Java `labelRequired`).
    pub fn label_required(&self) -> bool {
        self.label_required.get()
    }
}

impl SimpleValue for ContinueItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl GraphTargetItem for ContinueItem {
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

    fn append_to(&self, writer: &mut GraphTextWriter, _local_data: &LocalData) {
        writer.append("continue");
        if writer.is_nul_writer() {
            self.label_required
                .set(self.loop_id != writer.get_non_switch_loop());
            if self.label_required.get() {
                writer.set_loop_used(self.loop_id);
            }
        }
        if self.label_required.get() {
            writer.append(" loop");
            writer.append_long(self.loop_id);
        }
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
