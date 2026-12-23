// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.SOUNDINFO`
//! (`hashCode` not ported; equality is fieldwise
//! like upstream `equals`, envelope list compared
//! elementwise like `Arrays.deepEquals`).

use super::sound_envelope::SoundEnvelope;

/// Sound info (Java `SOUNDINFO`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "SoundInfo flags byte bits (syncStop/syncNoMultiple/hasEnvelope/hasLoops/hasOutPoint/hasInPoint) gate the following fields as independent spec bits"
)]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoundInfo {
    /// Reserved UB[2] (Java `reserved`).
    pub reserved: i32,
    /// Sync stop flag (Java `syncStop`).
    pub sync_stop: bool,
    /// Sync-no-multiple flag (Java `syncNoMultiple`).
    pub sync_no_multiple: bool,
    /// Has envelope flag (Java `hasEnvelope`).
    pub has_envelope: bool,
    /// Has loops flag (Java `hasLoops`).
    pub has_loops: bool,
    /// Has out-point flag (Java `hasOutPoint`).
    pub has_out_point: bool,
    /// Has in-point flag (Java `hasInPoint`).
    pub has_in_point: bool,
    /// In point (Java `inPoint`, when present).
    pub in_point: i64,
    /// Out point (Java `outPoint`, when present).
    pub out_point: i64,
    /// Loop count (Java `loopCount`, when present).
    pub loop_count: i32,
    /// Envelope records (Java `envelopeRecords`).
    pub envelope_records: Vec<SoundEnvelope>,
}
