// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundle for `flow::Flow::block_try` (split
//! out of `flow` for the 400-line layout limit).

use super::super::action_graph_source::ActionGraphSource;
use super::super::swf7::ActionTry;
use super::flow::Section;

/// Arguments for [`super::flow::Flow::block_try`].
pub(super) struct BlockTryArgs<'a1, 'a2, 'a3, 'a4> {
    pub code: &'a1 ActionGraphSource,
    pub container_index: usize,
    pub try_action: &'a2 ActionTry,
    pub boundaries: &'a3 [i32],
    pub sections: &'a4 [Section],
    pub after: usize,
    pub next_ip: i32,
}
