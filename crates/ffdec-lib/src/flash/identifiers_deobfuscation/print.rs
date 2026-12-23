// SPDX-License-Identifier: LGPL-3.0-or-later
//! Printable identifiers (defined in
//! `identifiers::print`, with the graph-token
//! append tail in `graph::identifiers_print`);
//! re-exported here for the existing path.

pub use crate::graph::identifiers_print::{
    append_obfuscated_identifier, foo_string, write_current_script_replacements,
};
pub use crate::identifiers::print::{
    clear_cache, print_identifier, print_identifier_detached, print_type_text,
};
