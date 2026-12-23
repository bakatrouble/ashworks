// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundle for `flow::Flow::block_try` (split
//! out of `flow` for the 400-line layout limit).

use super::super::action_graph_source::ActionGraphSource;
use super::super::swf7::ActionTry;
use super::flow::Section;

/// Arguments for [`super::flow::Flow::block_try`].
pub(super) struct BlockTryInputs<'a> {
    pub code: &'a ActionGraphSource,
    pub container_index: usize,
    pub try_action: &'a ActionTry,
    pub boundaries: &'a [i32],
    pub sections: &'a [Section],
    pub after: usize,
    pub next_ip: i32,
}
