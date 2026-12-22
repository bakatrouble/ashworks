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
pub struct BuildImportsArgs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub traits: &'a [Trait],
    pub method_index: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub ignore_package: Option<&'a DottedChain>,
    pub fully_qualified_names: &'a mut Vec<DottedChain>,
    pub generated: &'a mut GeneratedNamespaces,
}
