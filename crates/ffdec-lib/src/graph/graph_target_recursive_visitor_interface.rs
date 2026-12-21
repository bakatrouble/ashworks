// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.graph.GraphTargetRecursiveVisitorInterface`.
//!
//! `visit_all` carries the final
//! `AbstractGraphTargetRecursiveVisitor` body as the trait
//! default. Java's `Stack<GraphTargetItem>` parent stack is a
//! `Vec<ItemId>` here (bottom..top).

/// Recursive graph target visitor interface (Java
/// `GraphTargetRecursiveVisitorInterface`).
pub trait GraphTargetRecursiveVisitorInterface {
    /// Visits an item with its parent stack (Java `visit`).
    fn visit(
        &mut self,
        item: crate::graph::item_arena::ItemId,
        parent_stack: &[crate::graph::item_arena::ItemId],
    );

    /// Whether [`Self::visit`] reads the parent stack. When false the
    /// traversal adapter does not clone ancestor items onto a stack
    /// nobody reads.
    fn uses_parent_stack(&self) -> bool {
        false
    }

    /// Visits all items (Java
    /// `AbstractGraphTargetRecursiveVisitor.visitAll`, final
    /// there).
    fn visit_all(
        &mut self,
        items: &[crate::graph::item_arena::ItemId],
        parent_stack: &[crate::graph::item_arena::ItemId],
    ) {
        for item in items {
            self.visit(*item, parent_stack);
        }
    }
}
