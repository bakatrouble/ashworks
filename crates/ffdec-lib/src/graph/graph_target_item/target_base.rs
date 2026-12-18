// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared base state of `GraphTargetItem` (split of
//! `GraphTargetItem.java` at the base-state seam): the fields
//! every Java subclass carries via `super(...)` constructors.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use crate::flash::helpers::hilight::highlight_data::HighlightData;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE};

/// Shared state every target item carries (Java base-class fields).
pub struct TargetBase {
    /// Dialect (Java `dialect`).
    pub dialect: Option<Rc<dyn GraphTargetDialect>>,
    /// Source instruction (Java `src`, via constructor).
    pub src: Option<Rc<dyn GraphSourceItem>>,
    /// Line start instruction (Java `lineStartItem`).
    pub line_start_item: Option<Rc<dyn GraphSourceItem>>,
    /// Precedence (Java `precedence`).
    pub precedence: i32,
    /// Wrapped value (Java `value`; used e.g. by `PushItem`).
    pub value: Option<Box<dyn GraphTargetItem>>,
    /// Additional source positions (Java `moreSrc`, lazily created
    /// by `getMoreSrc()`; empty here until added to).
    pub more_src: Vec<GraphSourceItemPos>,
    /// First graph part (Java `firstPart`).
    pub first_part: Option<GraphPartRef>,
    /// Position (Java `pos`).
    pub pos: i32,
    /// Output position, -1 when unset (Java `outputPos`).
    pub output_pos: i32,
    /// Line (Java `line`).
    pub line: i32,
    /// Comment (Java `comment`).
    pub comment: String,
    /// Highlight source data (Java `srcData`, lazily
    /// created by `getSrcData()`; interior-mutable
    /// because printing mutates it through `&self`,
    /// and `Rc`-shared because the writer's offset
    /// frames hold the same cell Java passes by
    /// reference — mutations during `appendTo` are
    /// visible to spans recorded later in the print).
    pub src_data: Rc<RefCell<Option<HighlightData>>>,
}

impl Clone for TargetBase {
    /// Java `clone()` shares sub-objects; here the wrapped value is
    /// deep-cloned via `clone_box`, other fields are shared/cloned
    /// shallowly like Java references.
    fn clone(&self) -> Self {
        Self {
            dialect: self.dialect.clone(),
            src: self.src.clone(),
            line_start_item: self.line_start_item.clone(),
            precedence: self.precedence,
            value: self.value.as_ref().map(|v| v.clone_box()),
            more_src: self
                .more_src
                .iter()
                .map(|pos| GraphSourceItemPos::new(pos.item.clone(), pos.pos))
                .collect(),
            first_part: self.first_part.clone(),
            pos: self.pos,
            output_pos: self.output_pos,
            line: self.line,
            comment: self.comment.clone(),
            src_data: self.src_data.clone(),
        }
    }
}

impl Default for TargetBase {
    fn default() -> Self {
        Self::new(None, None, None, NOPRECEDENCE, None)
    }
}

impl TargetBase {
    /// Constructs the base state (Java constructors).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_item: Option<Rc<dyn GraphSourceItem>>,
        precedence: i32,
        value: Option<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            dialect,
            src,
            line_start_item,
            precedence,
            value,
            more_src: Vec::new(),
            first_part: None,
            pos: 0,
            output_pos: -1,
            line: 0,
            comment: String::new(),
            src_data: Rc::new(RefCell::new(None)),
        }
    }

    /// Mutable highlight data, created on first use
    /// (Java `getSrcData()`, GraphTargetItem.java:326-332).
    #[must_use]
    pub fn src_data_mut(&self) -> RefMut<'_, HighlightData> {
        RefMut::map(self.src_data.borrow_mut(), |slot| {
            slot.get_or_insert_with(HighlightData::default)
        })
    }

    /// Snapshot of the highlight data, if created
    /// (Java field read; no port consumer besides tests).
    #[must_use]
    pub fn src_data_snapshot(&self) -> Option<HighlightData> {
        self.src_data.borrow().clone()
    }

    /// Base with `NOPRECEDENCE` and no value (common Java
    /// `super(null, null, null, NOPRECEDENCE)` shape).
    #[must_use]
    pub fn noprec(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_item: Option<Rc<dyn GraphSourceItem>>,
    ) -> Self {
        Self::new(dialect, src, line_start_item, NOPRECEDENCE, None)
    }
}

impl std::fmt::Debug for TargetBase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TargetBase")
            .field("precedence", &self.precedence)
            .field("pos", &self.pos)
            .field("output_pos", &self.output_pos)
            .field("line", &self.line)
            .field("comment", &self.comment)
            .field("has_dialect", &self.dialect.is_some())
            .field("has_src", &self.src.is_some())
            .field("has_value", &self.value.is_some())
            .finish_non_exhaustive()
    }
}
