// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.AbstractGraphTargetVisitor`.
//!
//! Java: abstract class making `visitAll` final. Rust: marker
//! trait over [`GraphTargetVisitorInterface`]; blanket-implemented
//! for every visitor (the final `visit_all` body lives in the
//! interface trait default).

use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;

/// Abstract graph target visitor (Java
/// `AbstractGraphTargetVisitor`, marker trait).
pub trait AbstractGraphTargetVisitor: GraphTargetVisitorInterface {}

impl<T: GraphTargetVisitorInterface> AbstractGraphTargetVisitor for T {}
