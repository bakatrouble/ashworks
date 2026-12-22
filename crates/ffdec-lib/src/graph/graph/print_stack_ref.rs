// SPDX-License-Identifier: LGPL-3.0-or-later
//! `printGraph` entry wrapper and stack holder (split
//! of `Graph.java`).

use std::rc::Rc;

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

impl GraphContext {
    /// Walks graph parts converting them to target items
    /// (Java final `printGraph`): the no-`ret` overload.
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the 18-argument Java printGraph overload"
    )]
    pub fn print_graph(
        &mut self,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        parent: Option<GraphPartRef>,
        part: Option<GraphPartRef>,
        stop_part: Option<Vec<GraphPartRef>>,
        stop_part_kind: Option<Vec<StopPartKind>>,
        ret: Option<StmtList>,
        recursion_level: i32,
    ) -> StmtList {
        self.print_graph_inner(
            cx,
            stack,
            parent,
            part,
            stop_part,
            stop_part_kind,
            ret,
            recursion_level,
        )
    }
}
