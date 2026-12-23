// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.BranchStackResistant`:
//! an item passed on top of the stack when processing if branches
//! or loop bodies (a hack for AS1/2 `for..in` clauses).

/// Branch-stack-resistant marker (Java `BranchStackResistant`).
pub trait BranchStackResistant {}
