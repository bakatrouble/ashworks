//! Whole-file stage 1–2 pipeline: structured decode → per-body IR
//! decode → emit → verify → structured encode. This is the identity
//! transform (no passes run): its job is to prove decode→emit is
//! semantically identical on real files before any pass exists.
//!
//! Every emitted body is re-verified with [`crate::verify::verify_body`]
//! and re-decoded for instruction-stream equality; any failure is a
//! bounded [`IrError`] and no bytes are returned.

use crate::constant_pool::ConstantPool;
use crate::structured::{Abc, MethodBody as StructuredBody, decode_abc, encode_abc};
use crate::verify::{ExceptionEntry, MethodBody, MethodInfo, verify_body};

use super::emit::emit_method_body;
use super::ir::{IrError, IrMethod, decode_method_body};

fn to_verify_body(b: &StructuredBody) -> MethodBody {
    MethodBody {
        method: b.method,
        max_stack: b.max_stack,
        max_registers: b.max_locals,
        scope_depth: b.init_scope_depth,
        max_scope: b.max_scope_depth,
        code: b.code.clone(),
        exceptions: b
            .exceptions
            .iter()
            .map(|e| ExceptionEntry {
                from: e.from_offset,
                to: e.to_offset,
                target: e.target_offset,
                type_name: e.type_name,
                name: e.variable_name,
            })
            .collect(),
    }
}

/// `1 + param_count` register floor for a method-table index.
fn local_floor(abc: &Abc, method: u32) -> Result<u32, IrError> {
    let m = abc
        .methods
        .get(method as usize)
        .ok_or_else(|| IrError::File(format!("body method {method} past method table")))?;
    Ok(1u32.saturating_add(u32::try_from(m.params.len()).unwrap_or(u32::MAX)))
}

/// Decode every body of one ABC file into IR (method-table order of
/// the file's body table preserved).
pub fn decode_abc_ir(bytes: &[u8]) -> Result<(Abc, Vec<IrMethod>), IrError> {
    let abc = decode_abc(bytes).map_err(|e| IrError::File(e.to_string()))?;
    let mut out = Vec::with_capacity(abc.bodies.len());
    for b in &abc.bodies {
        let floor = local_floor(&abc, b.method)?;
        out.push(decode_method_body(
            &abc.pool,
            abc.minor,
            floor,
            &to_verify_body(b),
        )?);
    }
    Ok((abc, out))
}

fn method_info(abc: &Abc, method: u32) -> Result<MethodInfo, IrError> {
    let m = abc
        .methods
        .get(method as usize)
        .ok_or_else(|| IrError::File(format!("method {method} past method table")))?;
    Ok(MethodInfo {
        return_type: m.return_type,
        param_count: u32::try_from(m.params.len()).unwrap_or(u32::MAX),
    })
}

/// Identity round-trip of one ABC file through the IR. Returns the
/// re-encoded bytes; the structured model (pool, methods, metadata,
/// traits) is preserved, bodies are replaced by their emitted form.
pub fn round_trip_abc(bytes: &[u8]) -> Result<Vec<u8>, IrError> {
    let (mut abc, irs) = decode_abc_ir(bytes)?;
    let pool: &ConstantPool = &abc.pool;
    // Clone the pool view counts first (borrow split for verify).
    let method_count = u32::try_from(abc.methods.len()).unwrap_or(u32::MAX);
    let class_count = u32::try_from(abc.instances.len()).unwrap_or(u32::MAX);
    for (i, ir) in irs.iter().enumerate() {
        let emitted = emit_method_body(pool, ir)?;
        let info = method_info(&abc, ir.method)?;
        verify_body(pool, &info, &emitted, method_count, class_count)
            .map_err(|e| IrError::File(format!("body {i} failed post-emit verify: {e}")))?;
        // Instruction-stream identity: re-decode the emitted bytes.
        let floor = ir.local_floor;
        let again = decode_method_body(pool, ir.minor, floor, &emitted)
            .map_err(|e| IrError::File(format!("body {i} failed post-emit decode: {e}")))?;
        if !ir.same_instructions(&again) {
            return Err(IrError::File(format!(
                "body {i} instruction stream changed across decode->emit->decode"
            )));
        }
        let slot = abc
            .bodies
            .get_mut(i)
            .ok_or_else(|| IrError::File(format!("body {i} missing in structured model")))?;
        slot.max_stack = emitted.max_stack;
        slot.max_locals = emitted.max_registers;
        slot.max_scope_depth = emitted.max_scope;
        slot.code = emitted.code;
        slot.exceptions = emitted
            .exceptions
            .iter()
            .map(|e| crate::structured::Exception {
                from_offset: e.from,
                to_offset: e.to,
                target_offset: e.target,
                type_name: e.type_name,
                variable_name: e.name,
            })
            .collect();
    }
    encode_abc(&abc).map_err(|e| IrError::File(e.to_string()))
}
