// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.Callable`.
//!
//! Java `Object` in/out maps to [`crate::graph::eval_value::EcmaValue`]
//! (`None` for Java `null` results).

use crate::graph::eval_value::EcmaValue;

/// Callable interface (Java `Callable`).
pub trait Callable {
    /// Call a method with a name and arguments (Java
    /// `call(String, List<Object>)`).
    fn call_named(&self, method_name: &str, args: &[EcmaValue]) -> Option<EcmaValue>;
    /// Call with arguments (Java `call(List<Object>)`).
    fn call(&self, args: &[EcmaValue]) -> Option<EcmaValue>;
}
