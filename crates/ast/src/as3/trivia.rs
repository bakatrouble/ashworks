//! `NodeId`-keyed trivia side-table types: leading/trailing
//! comments and blank-line counts for numbered nodes (built by
//! `ash-asc-parser` from recorded lexer gaps by span match after
//! [`crate::as3::visit::number_nodes`]; the builder stays with the
//! parser because it needs the lexer token/gap stream).
//!
//! The AST itself stays trivia-free (comments never enter node
//! equality or diagnostics); a printer looks trivia up by `NodeId`
//! and a miss means "no trivia" — which is also the whole answer
//! for hand-built trees, whose zero spans never match a gap.

use ash_ids::NodeId;
use std::collections::HashMap;

/// Comment shape in the side table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentKind {
    /// `// …` (text includes the `//` prefix, no terminator).
    Line,
    /// `/* … */` including both delimiters, possibly multi-line.
    Block,
}

/// One comment attached to a node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TriviaComment {
    pub kind: CommentKind,
    /// Verbatim comment text as written.
    pub text: String,
}

/// Trivia attached to one numbered node.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NodeTrivia {
    /// Comments on their own lines before the node, in source order.
    pub leading: Vec<TriviaComment>,
    /// Same-line comments after the node's last token, in order.
    pub trailing: Vec<TriviaComment>,
    /// Empty lines between the previous token and this node
    /// (line terminators in the leading gap past the first).
    pub blank_lines_before: u32,
}

impl NodeTrivia {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.leading.is_empty() && self.trailing.is_empty() && self.blank_lines_before == 0
    }
}

/// `NodeId` → trivia for one numbered program. Unnumbered or
/// spanless nodes (hand-built trees) never appear: lookups miss.
#[derive(Clone, Debug, Default)]
pub struct TriviaTable {
    by_node: HashMap<NodeId, NodeTrivia>,
}

impl TriviaTable {
    /// Trivia for `id`, when any gap attached to that node.
    #[must_use]
    pub fn get(&self, id: NodeId) -> Option<&NodeTrivia> {
        self.by_node.get(&id)
    }

    /// Mutable trivia entry for `id` (created empty on first use);
    /// the parser-side builder accumulates into it.
    pub fn entry(&mut self, id: NodeId) -> &mut NodeTrivia {
        self.by_node.entry(id).or_default()
    }

    /// Number of nodes carrying trivia.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_node.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_node.is_empty()
    }
}
