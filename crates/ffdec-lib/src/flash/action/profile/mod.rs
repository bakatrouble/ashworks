// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `flash/action/profile/*` (SWF custom
//! profile actions).
//!
//! Documented deviations: Java reads profile actions
//! only when the matching `SwfProfile` is selected on
//! the `SWF` (`SWFInputStream.readAction` default
//! branch consults `swf.getSwfProfile()`); the port
//! stream carries no profile, so the reader keeps
//! dispatching these codes to `ActionUnknown` exactly
//! like the Java default-profile path, and the profile
//! actions are ported as the named integration seam
//! for a future profile selection. The
//! `FlasmLexer` (text-parser) constructors are deferred
//! with the pcode parser lane; the stream constructors
//! are ported.

/// Castle Crashers profile actions.
pub mod castlecrashers;
