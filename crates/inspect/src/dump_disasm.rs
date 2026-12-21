//! Disassembly section for `dump --disasm`: one objdump-style
//! listing per ABC unit plus one per top-level AVM1 action
//! stream, via `ash-avmasm`.

use crate::model::ParsedSwf;
use std::fmt::Write as _;

/// Disassembly section: one objdump-style listing per ABC unit
/// plus one per top-level AVM1 action stream. A malformed unit
/// renders an error line (never a panic, never aborts the rest
/// of the dump), mirroring the symbolic section.
pub(crate) fn abc_disasm_lines(swf: &ParsedSwf, opts: ash_avmasm::RenderOptions) -> String {
    let mut out = String::new();
    let units = swf.abc_units();
    let _ = writeln!(out, "abc_disasm_units: {}", units.len());
    for (_, reference) in units {
        match ash_avmasm::render_avm2_bytes(&reference.data, &opts) {
            Ok(text) => {
                let _ = writeln!(
                    out,
                    "abc{} tag_name={}",
                    reference.unit,
                    reference.name.as_deref().unwrap_or("-")
                );
                out.push_str(&text);
            }
            Err(e) => {
                let _ = writeln!(out, "abc{} disasm error: {e}", reference.unit);
            }
        }
    }
    out.push_str(&avm1_disasm_lines(swf));
    out
}

/// AVM1 sections: one listing per top-level action stream tag.
/// `DoAction` (code 12) payloads are the stream itself;
/// `DoInitAction` (code 59) payloads start with a sprite id
/// (u16) that is not part of the stream. Streams nested inside
/// sprites are not surfaced by the owned model.
fn avm1_disasm_lines(swf: &ParsedSwf) -> String {
    let mut out = String::new();
    for tag in &swf.tags {
        let payload: &[u8] = match tag.code {
            12 => &tag.payload,
            59 => tag.payload.get(2..).unwrap_or(&[]),
            _ => continue,
        };
        let _ = writeln!(out, "avm1 tag#{} {}", tag.index, tag.name);
        out.push_str(&ash_avmasm::render_avm1_actions(payload));
    }
    out
}
