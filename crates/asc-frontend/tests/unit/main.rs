//! Unit tests for `asc-frontend` (moved out of `src/` per the layout rules).
//!
//! Each topic file covers one source module through the public API only.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod api;
mod cfgap4_cast;
mod cfgaps;
mod cfgaps2;
mod chumsky_default;
mod chumsky_defines;
mod chumsky_members;
mod chumsky_spike;
mod chumsky_spike_more;
mod diag_code;
mod e4x_recovery;
mod for_recovery;
mod gt_close_recovery;
mod interface_recovery;
mod lexer;
mod lexer_logos;
mod limits;
mod parser_errors;
mod parser_fixtures;
mod parser_members;
mod parser_metadata;
mod parser_recovery;
mod parser_recovery_sites;
mod parser_typing;
mod probe_as3type;
mod probe_input_buffer;
mod probe_nodes;
mod probe_semantics;
mod recovery_cascades;
mod semantics_analysis;
mod semantics_argnull;
mod semantics_assign_readonly;
mod semantics_calls;
mod semantics_checks;
mod semantics_coerce;
mod semantics_const_assign;
mod semantics_deps;
mod semantics_deps_dotted;
mod semantics_dotted_scope;
mod semantics_dup;
mod semantics_function_assign;
mod semantics_increment;
mod semantics_inherit;
mod semantics_lookup;
mod semantics_member_load;
mod semantics_outside_pkg;
mod semantics_override;
mod semantics_override_validate;
mod semantics_resolve;
mod semantics_super_context;
mod semantics_super_protected;
mod semantics_this;
mod semantics_undef;
mod semantics_undefined_store;
mod semantics_validate;
mod semantics_vector_coerce;
mod trivia_audit;
mod type_lattice;
mod typed;

mod user_namespace_attrs;
