//! Shared fixture helpers for the const-fold / const-branch tests.

#![expect(
    dead_code,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "shared harness: helpers serve both const test modules; byte construction reinterprets i32 bit patterns"
)]

use abc_core::constant_pool::{C_PACKAGE_NS, ConstantPool, Multiname};
use abc_core::optimizer::emit::emit_method_body;
use abc_core::optimizer::ir::decode_method_body;
use abc_core::reader::Writer;
use abc_core::verify::{ExceptionEntry, MethodBody, MethodInfo, verify_body};

pub(crate) fn pool() -> ConstantPool {
    ConstantPool {
        ints: vec![0, 42, i32::MAX, i32::MIN, -1],
        uints: vec![0, 7],
        doubles: vec![0, f64::to_bits(1.5), f64::NAN.to_bits(), f64::to_bits(-0.0)],
        decimals: None,
        strings: vec![Vec::new(), b"void".to_vec(), b"x".to_vec(), b"y".to_vec()],
        namespaces: vec![(0, 0), (C_PACKAGE_NS, 0)],
        ns_sets: vec![Vec::new()],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 1 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 1, name: 3 },
        ],
    }
}
pub(crate) const VOID: MethodInfo = MethodInfo {
    return_type: 1,
    param_count: 0,
};
pub(crate) const TYPED: MethodInfo = MethodInfo {
    return_type: 2,
    param_count: 0,
};
pub(crate) fn body_code(code: Vec<u8>) -> MethodBody {
    MethodBody {
        method: 0,
        max_stack: 9,
        max_registers: 9,
        scope_depth: 0,
        max_scope: 9,
        code,
        exceptions: Vec::new(),
    }
}
pub(crate) fn decode(b: &MethodBody) -> abc_core::optimizer::ir::IrMethod {
    decode_method_body(&pool(), 16, 1, b).expect("decode")
}
pub(crate) fn ops(ir: &abc_core::optimizer::ir::IrMethod) -> Vec<u8> {
    ir.instrs.iter().map(|i| i.op).collect()
}
pub(crate) fn emit_code(info: MethodInfo, ir: &abc_core::optimizer::ir::IrMethod) -> Vec<u8> {
    let emitted = emit_method_body(&pool(), ir).expect("emit");
    verify_body(&pool(), &info, &emitted, 4, 2).expect("emitted must verify");
    emitted.code
}
pub(crate) fn exc(from: u32, to: u32, target: u32) -> ExceptionEntry {
    ExceptionEntry {
        from,
        to,
        target,
        type_name: 2,
        name: 0,
    }
}
pub(crate) fn pb(v: i8) -> Vec<u8> {
    vec![0x24, v as u8]
}
pub(crate) fn pshort(v: i32) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u30(v as u32);
    let mut out = vec![0x25];
    out.extend_from_slice(&w.into_inner());
    out
}
pub(crate) fn code_of(parts: &[&[u8]], tail: u8) -> Vec<u8> {
    let mut code = Vec::new();
    for p in parts {
        code.extend_from_slice(p);
    }
    code.push(tail);
    code
}

/// Minimal whole-file builder (mirrors the `optimizer_pure_pop` harness).
pub(crate) fn file_bytes(code: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u16(16);
    w.write_u16(46);
    pool().encode(&mut w);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u8(0);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(9);
    w.write_u30(9);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(u32::try_from(code.len()).unwrap_or(u32::MAX));
    w.write_bytes(code);
    w.write_u30(0);
    w.write_u30(0);
    w.into_inner()
}
