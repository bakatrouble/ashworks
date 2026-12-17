// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `flash/exporters/script` dependency
//! machinery feeding `Trait.writeImports`.

pub mod as3_script_exporter;
pub mod dependency;
pub mod dependency_parser;
pub mod dependency_type;
pub mod namespace_uses;

pub use dependency::Dependency;
pub use dependency_parser::{
    parse_dependencies_from_method_info, parse_dependencies_from_multiname,
    parse_dependencies_from_new_functions,
};
pub use dependency_type::DependencyType;
pub use namespace_uses::NamespaceUses;
