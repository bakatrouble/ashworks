// SPDX-License-Identifier: LGPL-3.0-or-later
//! Graph structure building: translation driver,
//! part population and command assembly (Java
//! `Graph` core: `translate`, `makeGraph`, `populate`).

pub mod cmd_list;
pub mod continue_search;
pub mod effective_context;
pub mod make_all_stack;
pub mod make_graph;
pub mod pops_temporaries;
pub mod populate;
pub mod script_end;
pub mod translate;
pub mod translate_part;
