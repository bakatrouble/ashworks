// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.graph.AbstractGraphTargetRecursiveVisitor`.
//!
//! Java: abstract class making `visitAll` final. Rust: marker
//! trait over [`GraphTargetRecursiveVisitorInterface`];
//! blanket-implemented for every recursive visitor.

use crate::graph::graph_target_recursive_visitor_interface::GraphTargetRecursiveVisitorInterface;

/// Abstract graph target recursive visitor (Java
/// `AbstractGraphTargetRecursiveVisitor`, marker trait).
pub trait AbstractGraphTargetRecursiveVisitor: GraphTargetRecursiveVisitorInterface {}

impl<T: GraphTargetRecursiveVisitorInterface> AbstractGraphTargetRecursiveVisitor for T {}
