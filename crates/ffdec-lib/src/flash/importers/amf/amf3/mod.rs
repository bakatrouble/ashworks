// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.importers.amf.amf3`
//! (see the file map in `docs/workflow/ffdec-lib-port.md`).

pub mod amf3_importer;
pub mod js_value;

pub use amf3_importer::{ImportedValue, string_to_amf, string_to_amf_map};
