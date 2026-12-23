// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/fastactionlist`: circular
//! doubly-linked action list with jump/container
//! indexes, used by the decompiler cleaners and the
//! AS1/2 deobfuscator.
//!
//! Arena adaptation: nodes are indices into the list's
//! item arena (see `action_item` module doc).

/// Fast list node (Java `ActionItem`).
pub mod action_item;
/// Collection-style accessors (Java `Collection` methods).
pub mod collection;
/// Fast action list core (Java `FastActionList`).
pub mod fast_action_list;
/// Circular iterator (Java `FastActionListIterator`).
pub mod fast_action_list_iterator;
/// Construction-time container/jump resolution.
pub mod init;
/// Bulk operations (Java `FastActionList` methods).
pub mod operations;
/// Reachable-flag passes.
pub mod reachable;

pub use action_item::FastActionItem;
pub use fast_action_list::FastActionList;
pub use fast_action_list_iterator::FastActionListIterator;
