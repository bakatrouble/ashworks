// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop structuring: loop discovery, handling and
//! while restructuring (Java `Graph` loop family).

pub mod get_loops;
mod get_loops_branches;
pub mod get_loops_try;
pub mod handle_loop;
pub mod handle_loop_transform;
pub mod loop_local_data;
pub mod loop_precontinue;
pub mod loop_walk_inputs;
pub mod loop_writeback;
pub mod restructure_while;
