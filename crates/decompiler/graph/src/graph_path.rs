// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.GraphPath`: a path through
//! the graph, recorded as the branch IPs where the path branched
//! and the branch index taken at each.

use std::fmt;

/// Represents a path in a graph (Java `GraphPath`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GraphPath {
    /// List of IPs where the path branched (Java `branchIps`).
    branch_ips: Vec<i32>,
    /// List of branch indices of which way the path went
    /// (Java `branchIndices`).
    branch_indices: Vec<i32>,
    /// Name of the root (Java `rootName`).
    pub root_name: String,
}

impl Default for GraphPath {
    /// Java `new GraphPath()`: empty root name, no branches.
    fn default() -> Self {
        Self::new()
    }
}

impl GraphPath {
    /// Constructs a `GraphPath` (Java `GraphPath()`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            branch_ips: Vec::new(),
            branch_indices: Vec::new(),
            root_name: String::new(),
        }
    }

    /// Constructs a `GraphPath` with the given root name
    /// (Java `GraphPath(String rootName)`).
    pub fn with_root(root_name: impl Into<String>) -> Self {
        Self {
            root_name: root_name.into(),
            ..Self::new()
        }
    }

    /// Constructs a `GraphPath` with root name, branch IPs and
    /// branch indices (Java `GraphPath(String, List, List)`).
    pub fn with_parts(
        root_name: impl Into<String>,
        branch_ips: &[i32],
        branch_indices: &[i32],
    ) -> Self {
        Self {
            branch_ips: branch_ips.to_vec(),
            branch_indices: branch_indices.to_vec(),
            root_name: root_name.into(),
        }
    }

    /// Constructs a `GraphPath` with the given branch IPs and
    /// indices and an empty root name (Java `GraphPath(List, List)`).
    #[must_use]
    pub fn from_branches(branch_ips: &[i32], branch_indices: &[i32]) -> Self {
        Self::with_parts(String::new(), branch_ips, branch_indices)
    }

    /// Branch IPs (Java `branchIps`).
    #[must_use]
    pub fn branch_ips(&self) -> &[i32] {
        &self.branch_ips
    }

    /// Branch indices (Java `branchIndices`).
    #[must_use]
    pub fn branch_indices(&self) -> &[i32] {
        &self.branch_indices
    }

    /// Checks whether the path starts with the given path
    /// (Java `startsWith`).
    #[must_use]
    pub fn starts_with(&self, p: &GraphPath) -> bool {
        if p.len() > self.len() {
            return false;
        }
        for i in 0..p.len() {
            if self.branch_ips[i] != p.branch_ips[i]
                || self.branch_indices[i] != p.branch_indices[i]
            {
                return false;
            }
        }
        true
    }

    /// Returns a new parent `GraphPath` with the given length
    /// (Java `parent`).
    #[must_use]
    pub fn parent(&self, len: usize) -> GraphPath {
        let mut par = GraphPath::with_root(self.root_name.clone());
        for i in 0..len {
            par.branch_ips.push(self.branch_ips[i]);
            par.branch_indices.push(self.branch_indices[i]);
        }
        par
    }

    /// Returns a new sub `GraphPath` with the given branch index
    /// and code position (Java `sub`).
    #[must_use]
    pub fn sub(&self, branch_index: i32, code_pos: i32) -> GraphPath {
        let mut next = GraphPath::with_parts(
            self.root_name.clone(),
            &self.branch_ips,
            &self.branch_indices,
        );
        next.branch_ips.push(code_pos);
        next.branch_indices.push(branch_index);
        next
    }

    /// Gets the length of the path (Java `length()`).
    #[must_use]
    pub fn len(&self) -> usize {
        self.branch_indices.len()
    }

    /// Whether the path has no branches.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.branch_indices.is_empty()
    }

    /// Gets the branch index at the given index (Java `get(int)`).
    #[must_use]
    pub fn get(&self, index: usize) -> i32 {
        self.branch_indices[index]
    }

    /// Gets the branch IP at the given index (Java `getKey(int)`).
    #[must_use]
    pub fn get_key(&self, index: usize) -> i32 {
        self.branch_ips[index]
    }
}

impl fmt::Display for GraphPath {
    /// Java `toString()`: root name, then `/ip:index` per branch.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.root_name)?;
        for (i, ip) in self.branch_ips.iter().enumerate() {
            write!(f, "/{}:{}", ip, self.branch_indices[i])?;
        }
        Ok(())
    }
}
