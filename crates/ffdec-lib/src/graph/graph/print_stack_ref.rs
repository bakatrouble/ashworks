// SPDX-License-Identifier: LGPL-3.0-or-later
//! `printGraph` entry wrapper and stack holder (split
//! of `Graph.java`).

use crate::graph::graph::print_graph_args::PrintGraphInnerArgs;
use std::rc::Rc;

use super::print_graph::print_graph_inner;
use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::StmtList;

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

/// Arguments for [`print_graph`].
pub struct PrintGraphArgs<'a1, 'a2, 'a3, 'a4> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub stack: &'a4 mut TranslateStack,
    pub parent: Option<GraphPartRef>,
    pub part: Option<GraphPartRef>,
    pub stop_part: Option<Vec<GraphPartRef>>,
    pub stop_part_kind: Option<Vec<StopPartKind>>,
    pub ret: Option<StmtList>,
    pub recursion_level: i32,
}

#[must_use]
pub fn print_graph(args: PrintGraphArgs<'_, '_, '_, '_>) -> StmtList {
    let PrintGraphArgs {
        graph,
        cx,
        stack,
        parent,
        part,
        stop_part,
        stop_part_kind,
        ret,
        recursion_level,
    } = args;
    print_graph_inner(PrintGraphInnerArgs {
        graph,
        cx,
        stack_in: stack,
        parent_in: parent,
        part_in: part,
        stop_part_in: stop_part,
        stop_part_kind_in: stop_part_kind,
        ret_in: ret,
        recursion_level,
    })
}
