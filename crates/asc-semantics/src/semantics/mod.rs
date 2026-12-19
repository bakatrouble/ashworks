//! Semantic pass: scopes, import resolution, and symbol tables.
//!
//! Mirrors the mandatory pre-codegen part of `ScriptCompiler` /
//! `Compiler.doCompile`: `FlowAnalyzer` fa_part1 (build scopes/slots) plus
//! the `resolveInheritance` glue (`findClass` / `findDefinition`), without
//! full flow typing or codegen. It records per-package class / interface /
//! namespace symbol tables, binds imports (exact + `.*`), and resolves every
//! bare-identifier load, qualifier, type name, and base/interface name.
//!
//! Separate-compilation rules (sources are compiled one file at a time,
//! and player globals live off-path):
//!
//! - Explicit and wildcard imports must resolve to a known package, a class
//!   in one, or a known-external prefix (`flash.`, `__AS3__.`, `mx.`, …).
//!   Otherwise they are errors.
//! - Base (`extends`) and interface (`implements`) names must resolve.
//!   Otherwise they are errors.
//! - Any other bare name that resolves nowhere is a *warning*, not an
//!   error: it may be a package sibling in a file off the source path, a
//!   player global, or dynamic code. Same-package names found in another
//!   source resolve silently.
//!
//! Scope notes: `var`/`const`/`function` bind in the nearest enclosing
//! function (or file/package/class/global) scope, mirroring AS3
//! function-scoped `var` — blocks introduce no scope. `catch` parameters
//! likewise hoist (resolution only; no flow analysis reads them).
//! `with` bodies get a scope in which every load resolves (members are
//! unknowable statically).

pub mod assign_const;
pub mod assign_load;
pub mod assign_lookup;
pub mod assign_readonly;
pub mod calls;
pub mod checks;
pub mod class_hierarchy;
pub mod coerce_arg_diag;
pub mod coerce_args;
pub mod coerce_compare;
pub mod coerce_infer;
pub mod coerce_stmt;
pub mod coerce_stmt_expr;
pub mod coerce_walk;
pub mod collect_assign;
pub mod collect_call;
pub mod collect_cast;
pub mod collect_class;
pub mod collect_ctrl;
pub mod collect_decl;
pub mod collect_expr;
pub mod collect_interface;
pub mod collect_load;
pub mod collect_member;
pub mod collect_stmt;
pub mod collect_var;
pub mod collect_visit;
pub mod core;
pub mod deps;
pub mod deps_call_base;
pub mod deps_harvest;
pub mod driver;
pub mod driver_assign;
pub mod driver_imports;
pub mod driver_resolve;
pub mod dup_init;
pub mod flow_checks;
pub mod import_use;
pub mod infer;
pub mod inherit_conflict;
pub mod inherit_match;
pub mod inherit_override;
pub mod inherit_provider;
pub mod inherit_views;
pub mod lint_warn;
pub mod literal_coercion;
pub mod lookup;
pub mod lookup_item;
pub mod lookup_search;
pub mod member_details;
pub mod multi_names;
pub mod namespaces;
pub mod receiver;
pub mod scope;
pub mod source_provider;
pub mod super_context;
pub mod symbols;
pub mod util;
pub mod validate;
pub mod vector_coerce;

pub use core::Resolver;
pub use deps::{DefinitionCatalog, DepKind, Dependency};
pub use flex_source::SourceProvider;
pub use lookup::{ScopeContext, ScopeSymbols, SymbolHit};
pub use multi_names::MultiNameUse;
pub use symbols::{
    Binding, BindingKind, Diagnostic, ItemInfo, PackageSymbols, Resolution, ScopeId, ScopeKind,
    Severity,
};
