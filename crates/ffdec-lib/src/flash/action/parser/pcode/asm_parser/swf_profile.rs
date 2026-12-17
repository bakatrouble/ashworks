// SPDX-License-Identifier: LGPL-3.0-or-later
//! Minimal `SwfProfile` parse hook for `ASMParser`.
//!
//! Java `flash/profiles/SwfProfile.java` is a full
//! interface (tag decoding, supported tags/actions,
//! `parseAction` at `SwfProfile.java:106`, `readAction`,
//! ...); only `parseAction` is consumed by
//! `ASMParser.parseAction` (`ASMParser.java:369-370`), and
//! no profile port exists in this crate yet. This trait
//! carries exactly that one method, with Java `null` as
//! `None`; the full profile port lands with its own slice
//! and can grow this trait (mapping recorded in the port
//! map).

use crate::flash::action::action::Action;

use super::super::action_parse_exception::ActionParseException;
use super::super::flasm_lexer::FlasmLexer;

/// SWF profile parse hook (Java `SwfProfile.parseAction`,
/// `SwfProfile.java:106`).
pub trait SwfProfile {
    /// Parses a profile-specific action (Java
    /// `parseAction(instructionName, lexer, constantPool,
    /// version, charset)`): `Ok(Some(action))` when the
    /// profile handles the instruction, `Ok(None)` for
    /// Java `null` (fall through to `Unknown_` handling).
    fn parse_action(
        &self,
        instruction_name: &str,
        lexer: &mut FlasmLexer,
        constant_pool: &[String],
        version: i32,
        charset: &str,
    ) -> Result<Option<Box<dyn Action>>, ActionParseException>;
}
