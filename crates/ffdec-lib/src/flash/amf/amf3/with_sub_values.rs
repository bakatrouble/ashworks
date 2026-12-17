// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.WithSubValues`
//! (interface for AMF3 objects that have sub values).

use super::Amf3Value;

/// Interface for AMF3 objects that have sub values
/// (Java `WithSubValues`).
pub trait WithSubValues {
    /// Sub values (Java `getSubValues`): keys and values in
    /// the order each Java implementation lists them.
    fn get_sub_values(&self) -> Vec<Amf3Value>;
}
