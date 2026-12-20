// SPDX-License-Identifier: LGPL-3.0-or-later
use ash_abc_core::operands::PoolDomain;
use ash_transplant_lib::walk::scan_operands;

const NEWCLASS: u8 = 0x58;
const CALLPROPERTY: u8 = 0x46;

#[test]
fn truncated_final_instruction_reports_nothing_from_it() {
    // newclass 2 (complete), then callproperty with only its multiname.
    let code = [NEWCLASS, 0x02, CALLPROPERTY, 0x01];
    let refs = scan_operands(&code, 16);
    assert_eq!(refs.len(), 1);
    assert_eq!(
        (refs[0].pool, refs[0].value, refs[0].offset),
        (PoolDomain::Class, 2, 1)
    );
}

#[test]
fn offsets_follow_canonical_encoding() {
    // Offsets are remap destinations, not input positions: first
    // newclass uses an overlong 2-byte U30 (value 2); canonical
    // re-encoding is 1 byte, so the second operand lands at offset
    // 3 (not its input offset 4). Retained exact offsets: they are
    // the semantic addresses delete/merge write back.
    let code = [NEWCLASS, 0x82, 0x00, NEWCLASS, 0x03];
    let refs = scan_operands(&code, 16);
    let got: Vec<(u32, usize)> = refs.iter().map(|r| (r.value, r.offset)).collect();
    assert_eq!(got, vec![(2, 1), (3, 3)]);
    // Negative control: already-canonical input reports the same
    // canonical offsets (offset = operand position after re-encode).
    let canon = [NEWCLASS, 0x02, NEWCLASS, 0x03];
    let refs = scan_operands(&canon, 16);
    let got: Vec<(u32, usize)> = refs.iter().map(|r| (r.value, r.offset)).collect();
    assert_eq!(got, vec![(2, 1), (3, 3)]);
}
