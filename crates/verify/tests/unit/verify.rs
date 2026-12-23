use ash_abc_core::verify::{MethodBody, MethodInfo};
use ash_abc_core::{ConstantPool, VerifyError, verify_method};
use ash_verify::{Check, verify_abc_bytes, verify_swf_bytes};

fn pool() -> ConstantPool {
    ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![],
        namespaces: vec![],
        ns_sets: vec![],
        multinames: vec![],
    }
}

fn body(code: Vec<u8>, max_registers: u32) -> MethodBody {
    MethodBody {
        method: 0,
        max_stack: 4,
        max_registers,
        scope_depth: 1,
        max_scope: 1,
        code,
        exceptions: vec![],
    }
}

fn check(code: Vec<u8>, max_registers: u32) -> Result<(), VerifyError> {
    verify_method(
        &pool(),
        &MethodInfo {
            return_type: 0,
            param_count: 0,
        },
        &body(code, max_registers),
        1,
        0,
    )
    .map(|_| ())
}

#[test]
fn valid_body_passes() {
    assert!(check(vec![0xd0, 0x47], 1).is_ok()); // getlocal0; returnvoid
}

#[test]
fn register_index_out_of_bounds_is_rejected() {
    let err = check(vec![0x62, 0x07, 0x47], 1).unwrap_err(); // getlocal 7
    assert!(
        matches!(err, VerifyError::LocalIndexOutOfBounds { .. }),
        "{err}"
    );
}

#[test]
fn misaligned_jump_target_is_rejected() {
    // jump +1 from pc 4 targets pc 5, the operand byte of `getlocal`.
    let err = check(vec![0x10, 0x01, 0x00, 0x00, 0x62, 0x05, 0x47], 6).unwrap_err();
    assert!(
        matches!(err, VerifyError::BranchTargetMisaligned { .. }),
        "{err}"
    );
}

#[test]
fn out_of_range_multiname_is_rejected() {
    let err = check(vec![0x5d, 0x63, 0x47], 1).unwrap_err(); // findpropstrict 99
    assert!(
        matches!(err, VerifyError::PoolIndexOutOfBounds { .. }),
        "{err}"
    );
}

#[test]
fn verify_abc_bytes_reports_no_finding_for_non_swf_bytes() {
    // A non-ABC payload must be reported as a bytecode finding, never panic.
    let findings = verify_abc_bytes(b"not abc", 0, 0, None);
    assert!(findings.iter().any(|f| f.check == Check::Bytecode));
}

#[test]
fn short_swf_bytes_are_an_error_not_a_panic() {
    assert!(verify_swf_bytes(b"short").is_err());
}
