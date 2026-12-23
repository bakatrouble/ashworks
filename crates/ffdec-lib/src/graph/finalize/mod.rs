// SPDX-License-Identifier: LGPL-3.0-or-later
//! Graph finalization: final passes over the
//! structured command list (Java `Graph`
//! final-process family).

pub mod change_breaks;
pub mod eliminate_breaks;
pub mod final_process;
pub mod finalize_phases;
pub mod loop_finalize;
