// SPDX-License-Identifier: LGPL-3.0-or-later
//! Closed enum of graph target item kinds.
//!
//! Replaces the former `GraphTargetItem` trait-object
//! hierarchy: items are stored as `Rc<GraphItem>` arena
//! slots and every operation dispatches by `match` on
//! the variant. Each variant boxes its item type
//! uniformly. The generated tables live under
//! `generated/` (layout-cap exempt); this module only
//! re-exports the enum.

mod generated;

pub use generated::GraphItem;
