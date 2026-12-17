// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `flash/exporters/script` dependency
//! machinery feeding `Trait.writeImports`.

pub mod dependency;
pub mod dependency_parser;
pub mod dependency_type;
pub mod namespace_uses;

pub use dependency::Dependency;
pub use dependency_parser::parse_dependencies_from_multiname;
pub use dependency_type::DependencyType;
pub use namespace_uses::NamespaceUses;
