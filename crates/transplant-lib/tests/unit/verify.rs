// SPDX-License-Identifier: LGPL-3.0-or-later

use crate::common::{body, method};
use ash_transplant_lib::delete::Valve;
use ash_transplant_lib::verify::verify_abc;
use swf::avm2::types::{AbcFile, Class, ConstantPool, MethodBody, Script};

fn abc_with(strings: Vec<Vec<u8>>, n_methods: usize, bodies: Vec<MethodBody>) -> AbcFile {
    AbcFile {
        major_version: 46,
        minor_version: 16,
        constant_pool: ConstantPool {
            ints: vec![],
            uints: vec![],
            doubles: vec![],
            strings,
            namespaces: vec![],
            namespace_sets: vec![],
            multinames: vec![],
        },
        methods: (0..n_methods).map(|_| method(0)).collect(),
        metadata: vec![],
        instances: vec![],
        classes: Vec::<Class>::new(),
        scripts: Vec::<Script>::new(),
        method_bodies: bodies,
    }
}

fn one_method_abc(code: Vec<u8>) -> AbcFile {
    abc_with(vec![b"x".to_vec()], 1, vec![body(0, code)])
}

#[test]
fn good_body_passes() {
    // pushstring 1; jump +0 (base 6) to the returnvoid at 6; returnvoid.
    // Boundaries are {0, 2, 6, 7}: the branch lands exactly on one.
    // The byte vector is a constructed *input* fixture (valid body by
    // the boundary derivation above), not an expected-output pin;
    // the mid-instruction negative is `branch_into_middle_of_instruction_fails`.
    let abc = one_method_abc(vec![0x2c, 0x01, 0x10, 0x00, 0x00, 0x00, 0x47]);
    assert!(verify_abc(&abc, &abc).is_ok());
}

#[test]
fn branch_into_middle_of_instruction_fails() {
    // Input body is clean (jump +0 lands on the returnvoid at 6); the
    // output body jumps +1 to offset 5, the middle of the 2-byte
    // pushstring at 4..6. Boundaries are {0, 4, 6, 7}: newly broken.
    let input = one_method_abc(vec![0x2c, 0x01, 0x10, 0x00, 0x00, 0x00, 0x47]);
    let bad = one_method_abc(vec![0x10, 0x01, 0x00, 0x00, 0x2c, 0x01, 0x47]);
    assert!(matches!(
        verify_abc(&bad, &input),
        Err(Valve::Verify { .. })
    ));
}

#[test]
fn newly_out_of_range_pool_operand_fails() {
    // pushstring 2 with only 1 string in the pool. The input pool held 3
    // entries, so index 2 was valid there: newly out of range.
    let input = abc_with(
        vec![b"x".to_vec(), b"y".to_vec(), b"z".to_vec()],
        1,
        vec![body(0, vec![0x2c, 0x02, 0x47])],
    );
    let bad = one_method_abc(vec![0x2c, 0x02, 0x47]);
    assert!(matches!(
        verify_abc(&bad, &input),
        Err(Valve::Verify { .. })
    ));
}

#[test]
fn pre_existing_branch_garbage_passes() {
    // The same mid-instruction branch, already present in the input, is
    // pre-existing damage (dead code the player never verifies), not ours.
    let bad = one_method_abc(vec![0x10, 0x01, 0x00, 0x00, 0x2c, 0x01, 0x47]);
    assert!(verify_abc(&bad, &bad).is_ok());
}
