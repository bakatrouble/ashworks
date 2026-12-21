// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.GraphTargetVisitorInterface`.
//!
//! `visit_all` carries the final `AbstractGraphTargetVisitor`
//! body (visit each item, ignore the return) as the trait default.

/// Graph target visitor interface (Java
/// `GraphTargetVisitorInterface`).
pub trait GraphTargetVisitorInterface {
    /// Visits a graph target item; return true to continue
    /// (Java `visit`).
    fn visit(&mut self, item: crate::graph::item_arena::ItemId) -> bool;

    /// Visits all items (Java `AbstractGraphTargetVisitor.visitAll`,
    /// final there).
    fn visit_all(&mut self, items: &[crate::graph::item_arena::ItemId]) {
        for item in items {
            self.visit(*item);
        }
    }
}
