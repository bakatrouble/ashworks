// SPDX-License-Identifier: LGPL-3.0-or-later
//! AVM2 script exporters (Java
//! `flash.exporters.script` AS3 side) with their
//! settings/modes.

/// Script export mode (defined in
/// `ffdec-swf::exporters::modes`); re-exported here.
pub mod modes {
    pub use ffdec_swf::exporters::modes::script_export_mode;
}
pub mod script;
pub mod settings;
