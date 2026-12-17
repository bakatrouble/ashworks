// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model`: the target items
//! (one Rust module per Java `*Item.java`) and `LocalData`.
//! Item modules land slice by slice in dependency order; see
//! `docs/workflow/ffdec-lib-port.md`.

pub mod local_data;
