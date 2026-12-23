// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.graph.GraphTargetItem`.
//! The former trait-object hierarchy is now the closed
//! [`GraphItem`](crate::graph::item_enum::GraphItem) enum;
//! shared tree operations (`appendTry`, visitors,
//! `toSource`) live in the `defaults`/`helpers`/
//! `append_try` submodules and operate on `&GraphItem`.

pub mod append_try;
pub mod defaults;
pub mod helpers;
pub mod precedence;
pub mod print_budget;
pub mod simplify;
pub mod target_base;
pub mod token_helpers;

mod needed_sources;

pub use helpers::objects_value_equals;
pub use needed_sources::default_needed_sources;
pub use precedence::*;
pub use simplify::simplify_something;
pub use target_base::TargetBase;
pub use token_helpers::{block_tokens, block_tokens_ids, commands_tokens, semicoloned_tokens};
