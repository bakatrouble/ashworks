// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundle for
//! `write_imports::build_imports` (split out of
//! `mod` for the 400-line layout limit).

use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::graph::dotted_chain::DottedChain;

use super::super::namespaces::GeneratedNamespaces;

/// Arguments for [`super::build_imports`].
pub struct BuildImportsArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6> {
    pub abc: &'a1 Rc<Abc>,
    pub abc_index: &'a2 AbcIndexing,
    pub traits: &'a3 [Trait],
    pub method_index: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub ignore_package: Option<&'a4 DottedChain>,
    pub fully_qualified_names: &'a5 mut Vec<DottedChain>,
    pub generated: &'a6 mut GeneratedNamespaces,
}
