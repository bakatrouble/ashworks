// SPDX-License-Identifier: LGPL-3.0-or-later
//! `printGraph` entry wrapper and stack holder (split
//! of `Graph.java`).

use crate::graph::print::print_inputs::PrintGraphInnerInputs;
use std::rc::Rc;

use crate::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::ir::print_arena::StmtList;
use crate::graph::print::print_graph::print_graph_with_cx;
use crate::graph::print::print_state::PrintCx;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

pub(crate) fn opt_ptr_eq(a: Option<&GraphPartRef>, b: &GraphPartRef) -> bool {
    a.is_some_and(|part| Rc::ptr_eq(part, b))
}

/// The working translate stack: borrows the caller's stack
/// until a loop entry clones it (Java `stack = stack.clone()`
/// rebinding), then owns the clone.
pub(crate) enum StackRef<'x> {
    Borrowed(&'x mut TranslateStack),
    Owned(Box<TranslateStack>),
}

impl StackRef<'_> {
    pub(crate) fn as_mut(&mut self) -> &mut TranslateStack {
        match self {
            StackRef::Borrowed(stack) => stack,
            StackRef::Owned(stack) => stack,
        }
    }
}

/// Read-only inputs of [`print_graph`].
pub struct PrintGraphInputs {
    pub parent: Option<GraphPartRef>,
    pub part: Option<GraphPartRef>,
    pub stop_part: Option<Vec<GraphPartRef>>,
    pub stop_part_kind: Option<Vec<StopPartKind>>,
    pub ret: Option<StmtList>,
    pub recursion_level: i32,
}

#[must_use]
pub fn print_graph(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    stack: &mut TranslateStack,
    inputs: &PrintGraphInputs,
) -> StmtList {
    let parent = inputs.parent.clone();
    let part = inputs.part.clone();
    let stop_part = inputs.stop_part.clone();
    let stop_part_kind = inputs.stop_part_kind.clone();
    let ret = inputs.ret.clone();
    let recursion_level = inputs.recursion_level;

    print_graph_with_cx(
        graph,
        cx,
        stack,
        &PrintGraphInnerInputs {
            parent_in: parent,
            part_in: part,
            stop_part_in: stop_part,
            stop_part_kind_in: stop_part_kind,
            ret_in: ret,
            recursion_level,
        },
    )
}
