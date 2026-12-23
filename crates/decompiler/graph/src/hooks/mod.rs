// SPDX-License-Identifier: LGPL-3.0-or-later
//! Graph dialect hooks: the `GraphHooks` trait,
//! its dispatch and base implementations (Java
//! `Graph` subclass hook surface).

pub mod graph_hooks_base;
pub mod hooks_dispatch;
pub mod hooks_trait;
pub mod hooks_trait_check;
pub mod loop_hooks;
