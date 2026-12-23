// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reachability: cached part reachability,
//! closure computation and common-part search
//! (Java `Graph` reachability family).

pub mod closure_plumbing;
pub mod common_part;
pub mod common_part_filtering;
pub mod graph_part_bitset;
pub mod graphreach_memo;
pub mod reachability_cache;
pub mod reachability_closure;
pub mod reachability_closure_answer;
pub mod reachability_closure_dp;
pub mod reachability_plumbing;
pub mod reachability_state;
pub mod reachable_parts;
pub mod reachable_walk;
pub mod reachable_walk_phases;
