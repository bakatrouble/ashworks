//! `ash-avmasm`: objdump-style instruction listings for AVM1 and
//! AVM2 code, built over the `swf` crate's opcode readers and the
//! structured `genco-lang-avmasm` instruction items.
//!
//! This is the consumer-side view layer behind
//! `ashworks inspect dump --disasm`: one decoded instruction model
//! (address, raw bytes, mnemonic with pool-resolved operands,
//! branch targets) rendered with plain `format!` columns —
//! `address [bytes padded to 30] mnemonic operands` — rather than
//! the round-trip ASM-source text the decompiler owns. Nothing
//! here depends on the decompiler crate; the listing items come
//! from `genco-lang-avmasm`, addresses/bytes are composed by the
//! renderers in this crate.

mod avm1;
mod avm2;
mod avm2_render;
mod pool_text;
mod stats;

pub use avm1::render_avm1_actions;
pub use avm2_render::{render_avm2_bytes, render_avm2_unit};

/// Rendering options for the disassembly views.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderOptions {
    /// Append the per-instruction stats suffix
    /// (` <index>:<stackpos><±delta>,<scopepos>`) computed by
    /// the control-flow walk in `stats`.
    pub stats: bool,
}

/// Raw-bytes cell for one listing line: `[` hex bytes `]`,
/// truncated with `...` past 30 columns so long actions never
/// push the mnemonic column out.
///
/// ```
/// use ash_avmasm::format_bytes_cell;
/// assert_eq!(format_bytes_cell(&[0xd0]), "[d0]");
/// assert_eq!(format_bytes_cell(&[0x88, 0x9c, 0x01, 0x15, 0x00, 0x20, 0x2d, 0x2d, 0x20, 0x74, 0x72]), "[88 9c 01 15 00 20 2d 2d 20...");
/// ```
#[must_use]
pub fn format_bytes_cell(raw: &[u8]) -> String {
    let mut cell = String::with_capacity(raw.len() * 3 + 2);
    cell.push('[');
    for (i, byte) in raw.iter().enumerate() {
        if i > 0 {
            cell.push(' ');
        }
        let _ = core::fmt::Write::write_fmt(&mut cell, format_args!("{byte:02x}"));
    }
    cell.push(']');
    if cell.len() > 30 {
        cell.truncate(27);
        cell.push_str("...");
    }
    cell
}
