//! Unit tests for `asc-semantics` (public API only; moved out of `src/` per the
//! layout rules; split from `asc-parser`/`asc-semantics`).
//!
//! Each topic file covers one source module through the public API only.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod builtin_calls;
mod cfgap4_cast;
mod diag_code;
mod probe_as3type;
mod probe_semantics;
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
mod semantics_import_shadow;
mod semantics_increment;
mod semantics_inherit;
mod semantics_lookup;
mod semantics_member_load;
mod semantics_outside_pkg;
mod semantics_override;
mod semantics_override_imported_ns;
mod semantics_override_validate;
mod semantics_resolve;
mod semantics_super_context;
mod semantics_super_protected;
mod semantics_this;
mod semantics_undef;
mod semantics_undefined_store;
mod semantics_validate;
mod semantics_vector_coerce;
mod source_provider;
mod type_lattice;
mod typed;
mod typed_ident_uses;
mod typed_namespaces;
