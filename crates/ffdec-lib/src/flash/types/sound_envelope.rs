// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.SOUNDENVELOPE`
//! (`hashCode` not ported; equality is fieldwise
//! like upstream `equals`).

/// Sound envelope point (Java `SOUNDENVELOPE`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SoundEnvelope {
    /// Position in 44kHz samples (Java `pos44`).
    pub pos44: i64,
    /// Left level (Java `leftLevel`).
    pub left_level: i32,
    /// Right level (Java `rightLevel`).
    pub right_level: i32,
}
