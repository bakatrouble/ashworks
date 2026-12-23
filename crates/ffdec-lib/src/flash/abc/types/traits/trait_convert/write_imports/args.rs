// SPDX-License-Identifier: LGPL-3.0-or-later
//! Input/output contexts for
//! `write_imports::build_imports` (split out of
//! `mod` for the 400-line layout limit). The bundles
//! themselves live in `graph::trait_convert_hooks` with
//! the hooks trait; re-exported here for the existing
//! `write_imports::args::` paths.

pub use crate::graph::trait_convert_hooks::{BuildImportsInputs, BuildImportsOutputs};
