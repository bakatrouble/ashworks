// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.BreakItem`.
//!
//! `label_required` is mutated by `appendTo` in Java (nul-writer
//! measuring pass); `Cell<bool>` preserves that single-threaded
//! mutation through `&self`.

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

/// Break statement (Java `BreakItem`).
#[derive(Debug, Clone)]
pub struct BreakItem {
    base: TargetBase,
    /// Loop id (Java `loopId`).
    pub loop_id: i64,
    label_required: Cell<bool>,
    /// Placed at the end of the script/function (Java
    /// `isScriptEnd`).
    pub is_script_end: bool,
}

impl BreakItem {
    /// Constructs a break item (Java constructor).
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
            is_script_end: false,
        }
    }

    /// Whether a label is required (Java `labelRequired`, set
    /// during the nul-writer measuring pass).
    pub fn label_required(&self) -> bool {
        self.label_required.get()
    }

    fn dialect_allows_multilevel(&self) -> bool {
        // Java dereferences dialect in the labelRequired branches
        // (NPE when null); Rust treats a missing dialect as
        // not-allowing (the AS2 dialect returns false there).
        self.base
            .dialect
            .as_ref()
            .is_some_and(|dialect| dialect.does_allow_multilevel_breaks())
    }
}

impl SimpleValue for BreakItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl GraphTargetItem for BreakItem {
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
        if writer.is_nul_writer() {
            self.label_required.set(self.loop_id != writer.get_loop());
            if self.label_required.get() {
                if !self.dialect_allows_multilevel() && self.is_script_end {
                    writer.append("return");
                    return;
                }
                writer.set_loop_used(self.loop_id);
            }
        }
        if self.label_required.get() && !self.dialect_allows_multilevel() && self.is_script_end {
            writer.append("return");
            return;
        }
        writer.append("break");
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
