// SPDX-License-Identifier: LGPL-3.0-or-later
use abc::operands::PoolDomain as Pool;
use abc_transplant::walk::scan_operands;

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
        (Pool::Class, 2, 1)
    );
}

#[test]
fn offsets_follow_canonical_encoding() {
    // First newclass uses an overlong 2-byte U30 (value 2); the canonical
    // re-encoding is 1 byte, so the second operand reports offset 3, not 4.
    let code = [NEWCLASS, 0x82, 0x00, NEWCLASS, 0x03];
    let refs = scan_operands(&code, 16);
    let got: Vec<(u32, usize)> = refs.iter().map(|r| (r.value, r.offset)).collect();
    assert_eq!(got, vec![(2, 1), (3, 3)]);
}
