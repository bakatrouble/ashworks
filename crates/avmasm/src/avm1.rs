//! AVM1 (AS1/2 actions) disassembly: action streams decoded
//! with the `swf` crate's AVM1 reader and rendered in the same
//! objdump columns as the AVM2 view (address, raw-bytes cell
//! padded to 30, mnemonic + operands). Container actions
//! (`Try`, `DefineFunction`, `DefineFunction2`, `With`) recurse
//! into their bodies with absolute addresses derived from the
//! raw action layout, so nested lines keep the top-level
//! stream's address space.
//!
//! Block shape mirrors the ASM-source container grammar:
//!
//! ```text
//! 01a5 [8f 09 00 ...] Try {
//!   ...
//! }
//! Catch "e" {
//!   ...
//! }
//! ```
//!
//! `ConstantPool` actions replace the running string pool used
//! to resolve later `Push constant<N>` values. Branch targets
//! render as `loc…` labels on their own line before the
//! targeted action.

use genco_lang_avmasm::{InstructionItem, Operand};
use std::collections::HashSet;
use std::fmt::Write as _;
use swf::WINDOWS_1252;
use swf::avm1::read::Reader;
use swf::avm1::types::Try;
use swf::avm1::types::{Action, CatchVar, Value};
use swf::extensions::ReadSwfExt as _;

struct Decoded<'a> {
    addr: usize,
    width: usize,
    action: Action<'a>,
}

fn decode_stream(bytes: &[u8]) -> (Vec<Decoded<'_>>, usize) {
    let mut out = Vec::new();
    let mut reader = Reader::new(bytes);
    let mut pos = 0usize;
    loop {
        let before = reader.as_slice().len();
        let Ok(action) = reader.read_action() else {
            break;
        };
        let width = before - reader.as_slice().len();
        if width == 0 {
            break;
        }
        let is_end = matches!(action, Action::End);
        out.push(Decoded {
            addr: pos,
            width,
            action,
        });
        pos += width;
        if is_end {
            break;
        }
    }
    (out, bytes.len() - pos)
}

fn u16le(bytes: &[u8], pos: usize) -> usize {
    usize::from(u16::from_le_bytes([
        bytes.get(pos).copied().unwrap_or(0),
        bytes.get(pos + 1).copied().unwrap_or(0),
    ]))
}

fn cstr_len(bytes: &[u8], mut pos: usize) -> usize {
    let start = pos;
    while bytes.get(pos).copied().unwrap_or(0) != 0 && pos < bytes.len() {
        pos += 1;
    }
    pos - start
}

/// Absolute addresses of a `Try` action's three bodies:
/// header is opcode+len (3) + flags (1) + three u16 sizes +
/// catch variable (1 byte register or NUL-terminated name).
fn try_bases(raw: &[u8], addr: usize, try_len: usize, catch_len: usize) -> (usize, usize, usize) {
    let flags = raw.get(3).copied().unwrap_or(0);
    let var_len = if flags & 0x04 != 0 {
        1
    } else {
        cstr_len(raw, 10) + 1
    };
    let try_base = addr + 10 + var_len;
    let catch_base = try_base + try_len;
    let finally_base = catch_base + catch_len;
    (try_base, catch_base, finally_base)
}

/// Offset of the actions slice inside a `DefineFunction`
/// (v1) action: name cstr + param count + param cstrs +
/// code length u16.
fn define_function_actions_offset(raw: &[u8]) -> usize {
    let mut pos = 3 + cstr_len(raw, 3) + 1;
    let num_params = u16le(raw, pos);
    pos += 2;
    for _ in 0..num_params {
        pos += cstr_len(raw, pos) + 1;
    }
    pos + 2
}

/// Offset of the actions slice inside a `DefineFunction2`
/// action: name cstr + param count + register count + flags +
/// per-param (register byte + name cstr) + code length u16.
fn define_function2_actions_offset(raw: &[u8]) -> usize {
    let mut pos = 3 + cstr_len(raw, 3) + 1;
    let num_params = u16le(raw, pos);
    pos += 2 + 1 + 2;
    for _ in 0..num_params {
        pos += 1 + cstr_len(raw, pos + 1) + 1;
    }
    pos + 2
}

fn push_operands(values: &Value<'_>, pool: &[String]) -> Vec<Operand> {
    match values {
        Value::Undefined => vec![Operand::Undefined],
        Value::Null => vec![Operand::Null],
        Value::Bool(b) => vec![Operand::Bool(*b)],
        Value::Int(v) => vec![Operand::Integer(i64::from(*v))],
        Value::Float(v) => vec![Operand::Float(*v)],
        Value::Double(v) => vec![Operand::Double(*v)],
        Value::Str(s) => vec![Operand::Str(s.to_string_lossy(WINDOWS_1252))],
        Value::Register(r) => vec![Operand::Register(u32::from(*r))],
        Value::Invalid { .. } => vec![Operand::Raw("invalid".to_owned())],
        Value::ConstantPool(i) => pool.get(usize::from(*i)).map_or_else(
            || vec![Operand::Constant(u32::from(*i))],
            |resolved| vec![Operand::Str(resolved.clone())],
        ),
    }
}

fn debug_name_and_remainder(action: &Action<'_>) -> (String, String) {
    let dbg = format!("{action:?}");
    let name = dbg.split(['(', ' ', '{']).next().unwrap_or("?").to_owned();
    let rest = dbg
        .strip_prefix(&name)
        .unwrap_or("")
        .trim()
        .trim_start_matches('(')
        .trim_end_matches(')')
        .to_owned();
    (name, rest)
}

fn branch_target(addr: usize, width: usize, offset: i16) -> usize {
    usize::try_from(i64::try_from(addr + width).unwrap_or(i64::MAX) + i64::from(offset))
        .unwrap_or(usize::MAX)
}

#[expect(
    clippy::too_many_arguments,
    reason = "container arms share the line context verbatim"
)]
fn render_container(
    action: &Action<'_>,
    raw: &[u8],
    addr: usize,
    cell: &str,
    indent: &str,
    depth: usize,
    pool: &mut Vec<String>,
    out: &mut String,
) -> bool {
    match action {
        Action::Try(t) => {
            let (try_base, catch_base, finally_base) =
                try_bases(raw, addr, t.try_body.len(), catch_len(t));
            let _ = writeln!(out, "{indent}{addr:04x} {cell:<30} Try {{");
            render_stream(t.try_body, try_base, pool, depth + 1, out);
            let _ = writeln!(out, "{indent}}}");
            if let Some((var, catch_body)) = &t.catch_body {
                let var_text = match var {
                    CatchVar::Var(name) => {
                        format!("{:?}", name.to_string_lossy(WINDOWS_1252))
                    }
                    CatchVar::Register(r) => format!("register{r}"),
                };
                let _ = writeln!(out, "{indent}Catch {var_text} {{");
                render_stream(catch_body, catch_base, pool, depth + 1, out);
                let _ = writeln!(out, "{indent}}}");
            }
            if let Some(finally_body) = &t.finally_body {
                let _ = writeln!(out, "{indent}Finally {{");
                render_stream(finally_body, finally_base, pool, depth + 1, out);
                let _ = writeln!(out, "{indent}}}");
            }
        }
        Action::DefineFunction2(f) => {
            let mut operands = vec![Operand::Str(f.name.to_string_lossy(WINDOWS_1252))];
            operands.push(Operand::Index(
                u64::try_from(f.params.len()).unwrap_or(u64::MAX),
            ));
            operands.push(Operand::Index(u64::from(f.register_count)));
            let item = InstructionItem::new("DefineFunction2", operands);
            let _ = writeln!(out, "{indent}{addr:04x} {cell:<30} {} {{", item.render());
            let body_base = addr + define_function2_actions_offset(raw);
            render_stream(f.actions, body_base, pool, depth + 1, out);
            let _ = writeln!(out, "{indent}}}");
        }
        Action::DefineFunction(f) => {
            let mut operands = vec![Operand::Str(f.name.to_string_lossy(WINDOWS_1252))];
            for param in &f.params {
                operands.push(Operand::Str(param.to_string_lossy(WINDOWS_1252)));
            }
            let item = InstructionItem::new("DefineFunction", operands);
            let _ = writeln!(out, "{indent}{addr:04x} {cell:<30} {} {{", item.render());
            let body_base = addr + define_function_actions_offset(raw);
            render_stream(f.actions, body_base, pool, depth + 1, out);
            let _ = writeln!(out, "{indent}}}");
        }
        Action::With(w) => {
            let _ = writeln!(out, "{indent}{addr:04x} {cell:<30} With {{");
            render_stream(w.actions, addr + 5, pool, depth + 1, out);
            let _ = writeln!(out, "{indent}}}");
        }
        _ => return false,
    }
    true
}

fn render_stream(
    bytes: &[u8],
    base: usize,
    pool: &mut Vec<String>,
    depth: usize,
    out: &mut String,
) {
    let indent = "  ".repeat(depth);
    let (decoded, tail) = decode_stream(bytes);
    let mut labels: HashSet<usize> = HashSet::new();
    for d in &decoded {
        let target = match &d.action {
            Action::Jump(j) => Some(branch_target(base + d.addr, d.width, j.offset)),
            Action::If(c) => Some(branch_target(base + d.addr, d.width, c.offset)),
            _ => None,
        };
        if let Some(t) = target {
            labels.insert(t);
        }
    }
    for d in &decoded {
        let addr = base + d.addr;
        let raw = &bytes[d.addr..d.addr + d.width];
        if labels.contains(&addr) {
            let _ = writeln!(out, "{indent}loc{addr:04x}:");
        }
        let cell = crate::format_bytes_cell(raw);
        if render_container(&d.action, raw, addr, &cell, &indent, depth, pool, out) {
            continue;
        }
        match &d.action {
            Action::ConstantPool(raw_pool) => {
                *pool = raw_pool
                    .clone()
                    .map(|r| r.map_or_else(|_| String::new(), |s| s.to_string_lossy(WINDOWS_1252)))
                    .collect();
                let operands: Vec<Operand> = pool.iter().map(|s| Operand::Str(s.clone())).collect();
                let item = InstructionItem::new("ConstantPool", operands);
                let _ = writeln!(out, "{indent}{addr:04x} {cell:<30} {}", item.render());
            }
            Action::Push(values) => {
                let mut operands = Vec::new();
                for value in values.clone().flatten() {
                    operands.extend(push_operands(&value, pool));
                }
                let item = InstructionItem::new("Push", operands);
                let _ = writeln!(out, "{indent}{addr:04x} {cell:<30} {}", item.render());
            }
            Action::Jump(j) => {
                let item = InstructionItem::new(
                    "Jump",
                    vec![Operand::Label(format!(
                        "loc{:04x}",
                        branch_target(addr, d.width, j.offset)
                    ))],
                );
                let _ = writeln!(out, "{indent}{addr:04x} {cell:<30} {}", item.render());
            }
            Action::If(c) => {
                let item = InstructionItem::new(
                    "If",
                    vec![Operand::Label(format!(
                        "loc{:04x}",
                        branch_target(addr, d.width, c.offset)
                    ))],
                );
                let _ = writeln!(out, "{indent}{addr:04x} {cell:<30} {}", item.render());
            }
            other => {
                let (name, rest) = debug_name_and_remainder(other);
                let operands = if rest.is_empty() {
                    Vec::new()
                } else {
                    vec![Operand::Raw(rest)]
                };
                let item = InstructionItem::new(&name, operands);
                let _ = writeln!(out, "{indent}{addr:04x} {cell:<30} {}", item.render());
            }
        }
    }
    if tail > 0 {
        let _ = writeln!(out, "{indent}; tail={tail}");
    }
}

fn catch_len(t: &Try<'_>) -> usize {
    t.catch_body.as_ref().map_or(0, |(_, body)| body.len())
}

/// Render one top-level AVM1 action stream (a `DoAction`
/// payload) as objdump-style listing lines. Never fails:
/// undecodable trailing bytes end with a `; tail=` note.
#[must_use]
pub fn render_avm1_actions(bytes: &[u8]) -> String {
    let mut pool: Vec<String> = Vec::new();
    let mut out = String::new();
    render_stream(bytes, 0, &mut pool, 0, &mut out);
    out
}
