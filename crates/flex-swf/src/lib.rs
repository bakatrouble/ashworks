//! `flex-swf`: `flash.swf.*` — full SWF loading, parsing and writing.
//!
//! Everything SWF goes through Ruffle's `swf` crate: decompress → parse
//! → re-encode. There are no hand-rolled SWF header/tag types here; the
//! logic of our own is the round-trip harness and its lossy-gate policy
//! (see [`roundtrip`]) plus borrowed raw-tag passthrough that preserves
//! payloads and short/long header forms byte-for-byte (see [`raw`]).

/// Crate identifier, mirroring the Java package family it ports.
pub const CRATE_NAME: &str = "flex-swf";

/// Decompress → parse → re-encode over Ruffle `swf` 0.4.
///
/// Parse/write only — no player, no AVM execution. See [`roundtrip`] for the
/// lossy-gate policy.
pub mod limits;
pub mod raw;
pub mod roundtrip;
pub mod write;

/// Placeholder entry point for future SWF pipeline stages.
#[must_use]
pub fn stub() -> &'static str {
    CRATE_NAME
}
