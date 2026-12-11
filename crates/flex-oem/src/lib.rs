//! `flex-oem`: `flex-compiler-oem` API surface
//! (later reuse by `fcsh`/`compc`).
//!
//! Skeleton only — no logic yet.

/// Crate identifier, mirroring the Java package family it ports.
pub const CRATE_NAME: &str = "flex-oem";

/// Placeholder entry point for the future OEM API.
#[must_use]
pub fn stub() -> &'static str {
    CRATE_NAME
}
