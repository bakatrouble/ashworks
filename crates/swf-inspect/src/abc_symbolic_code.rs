//! Method-body rendering for the symbolic ABC dump: instructions
//! decoded with the `swf` crate's AVM2 opcode reader, operands
//! resolved against the constant pool, branches and exception
//! bounds rendered as instruction labels.
//!
//! Opcodes the `swf` decoder does not model (version-gated numeric
//! pools such as `pushdecimal`, pre-17 twins) decode as single bare
//! bytes with their hex value; a truncated final instruction is
//! reported as an undecoded tail. Neither case panics.

use crate::abc_symbolic_pool::{
    idx_usize, multiname_text, namespace_text, string_text, trait_text,
};
use std::collections::HashMap;
use std::fmt::Write as _;
use swf::avm2::read::Reader;
use swf::avm2::types::{AbcFile, ConstantPool, MethodBody, Op};
use swf::error::AbcParseError;
use swf::extensions::ReadSwfExt as _;

/// One decoded instruction: wire byte, address, decoded op when the
/// `swf` reader models it, and total encoded width.
pub(crate) struct Insn {
    pub byte: u8,
    pub addr: usize,
    pub width: usize,
    pub op: Option<Op>,
}

/// Decode a code buffer instruction by instruction. Unknown opcode
/// bytes decode bare (width 1, `op: None`) and decoding continues;
/// a truncated final instruction ends the stream as tail bytes.
pub(crate) fn decode(code: &[u8]) -> (Vec<Insn>, usize) {
    let mut insns = Vec::new();
    let mut pos = 0usize;
    while pos < code.len() {
        let suffix = &code[pos..];
        let mut reader = Reader::new(suffix);
        match reader.read_op() {
            Ok(op) => {
                let consumed = suffix.len() - reader.as_slice().len();
                if consumed == 0 {
                    break;
                }
                insns.push(Insn {
                    byte: suffix[0],
                    addr: pos,
                    width: consumed,
                    op: Some(op),
                });
                pos += consumed;
            }
            Err(AbcParseError::IllegalOpcode { opcode }) => {
                insns.push(Insn {
                    byte: opcode,
                    addr: pos,
                    width: 1,
                    op: None,
                });
                pos += 1;
            }
            Err(_) => break,
        }
    }
    (insns, code.len() - pos)
}

/// Method-table indices an instruction references (closure and
/// call targets), for canonical ordering of unowned methods.
pub(crate) fn method_refs(op: &Op) -> Vec<u32> {
    match op {
        Op::NewFunction { index } | Op::CallStatic { index, .. } => vec![index.as_u30()],
        Op::CallMethod { index, .. } => vec![*index],
        _ => vec![],
    }
}

fn label_at(map: &HashMap<usize, usize>, code_len: usize, target: i64) -> String {
    let Ok(t) = usize::try_from(target) else {
        return format!("@{target}");
    };
    if t == code_len {
        return "end".to_owned();
    }
    map.get(&t)
        .map_or_else(|| format!("@{t}"), |i| format!("I{i}"))
}

fn class_name(pool: &ConstantPool, abc: &AbcFile, wire: u32) -> String {
    idx_usize(wire)
        .and_then(|i| abc.instances.get(i))
        .map_or_else(
            || format!("<bad-class#{wire}>"),
            |inst| multiname_text(pool, inst.name),
        )
}

/// Render one instruction's operands symbolically (opcode byte is
/// rendered by the caller).
#[expect(
    clippy::too_many_lines,
    reason = "one arm per resolved operand shape; the catch-all renders raw-op Debug"
)]
fn operands_text(
    pool: &ConstantPool,
    abc: &AbcFile,
    ins: &Insn,
    addrs: &HashMap<usize, usize>,
    code_len: usize,
    resolve_method: &dyn Fn(u32) -> String,
) -> String {
    let Some(op) = &ins.op else {
        return format!("{}", ins.byte);
    };
    let branch = |offset: i32| -> String {
        let base = i64::try_from(ins.addr + ins.width).unwrap_or(i64::MAX);
        label_at(addrs, code_len, base + i64::from(offset))
    };
    let switch_target = |offset: i32| -> String {
        let base = i64::try_from(ins.addr).unwrap_or(i64::MAX);
        label_at(addrs, code_len, base + i64::from(offset))
    };
    match op {
        Op::Jump { offset }
        | Op::IfEq { offset }
        | Op::IfFalse { offset }
        | Op::IfGe { offset }
        | Op::IfGt { offset }
        | Op::IfLe { offset }
        | Op::IfLt { offset }
        | Op::IfNe { offset }
        | Op::IfNge { offset }
        | Op::IfNgt { offset }
        | Op::IfNle { offset }
        | Op::IfNlt { offset }
        | Op::IfStrictEq { offset }
        | Op::IfStrictNe { offset }
        | Op::IfTrue { offset } => branch(*offset),
        Op::LookupSwitch(switch) => {
            let cases: Vec<String> = switch
                .case_offsets
                .iter()
                .map(|o| switch_target(*o))
                .collect();
            format!(
                "default={} cases=[{}]",
                switch_target(switch.default_offset),
                cases.join(",")
            )
        }
        Op::GetSuper { index }
        | Op::SetSuper { index }
        | Op::GetDescendants { index }
        | Op::DeleteProperty { index }
        | Op::FindDef { index }
        | Op::FindProperty { index }
        | Op::FindPropStrict { index }
        | Op::GetLex { index }
        | Op::GetProperty { index }
        | Op::InitProperty { index }
        | Op::SetProperty { index }
        | Op::IsType { index }
        | Op::Coerce { index } => multiname_text(pool, *index),
        Op::AsType { type_name } => multiname_text(pool, *type_name),
        Op::CallSuper { index, num_args }
        | Op::CallProperty { index, num_args }
        | Op::CallPropLex { index, num_args }
        | Op::CallPropVoid { index, num_args }
        | Op::ConstructProp { index, num_args }
        | Op::CallSuperVoid { index, num_args } => {
            format!("{} argc={num_args}", multiname_text(pool, *index))
        }
        Op::Dxns { index }
        | Op::PushString { value: index }
        | Op::DebugFile { file_name: index } => crate::abc_symbolic_pool::string_text(pool, *index),
        Op::PushNamespace { value } => namespace_text(pool, *value),
        Op::PushInt { value } => format!(
            "int:{}",
            crate::abc_symbolic_pool::int_at(pool, value.as_u30())
        ),
        Op::PushUint { value } => {
            format!(
                "uint:{}",
                crate::abc_symbolic_pool::uint_at(pool, value.as_u30())
            )
        }
        Op::PushDouble { value } => {
            format!(
                "double:{}",
                crate::abc_symbolic_pool::double_at(pool, value.as_u30())
            )
        }
        Op::NewFunction { index } => resolve_method(index.as_u30()),
        Op::CallStatic { index, num_args } => {
            format!("{} argc={num_args}", resolve_method(index.as_u30()))
        }
        Op::CallMethod { index, num_args } => {
            format!("{} argc={num_args}", resolve_method(*index))
        }
        Op::NewClass { index } => class_name(pool, abc, index.as_u30()),
        Op::NewCatch { index } => format!("#{}", index.as_u30()),
        Op::Debug {
            is_local_register,
            register_name,
            register,
            extra,
        } => format!(
            "local={is_local_register} name={} reg={register} extra={extra}",
            crate::abc_symbolic_pool::string_text(pool, *register_name)
        ),
        Op::PushByte { value } => format!("{value}"),
        Op::PushShort { value } => format!("{value}"),
        Op::GetScopeObject { index } => format!("{index}"),
        _ => format!("{op:?}"),
    }
}

/// Render one method body: header facts, exception bounds as
/// instruction labels, then one symbolic line per instruction.
pub(crate) fn body_text(
    abc: &AbcFile,
    body: &MethodBody,
    resolve_method: &dyn Fn(u32) -> String,
) -> String {
    let pool = &abc.constant_pool;
    let mut s = format!(
        "  body stack={} locals={} init_scope={} max_scope={}\n",
        body.max_stack, body.num_locals, body.init_scope_depth, body.max_scope_depth
    );
    let (insns, tail) = decode(&body.code);
    let mut addrs: HashMap<usize, usize> = HashMap::new();
    for (i, ins) in insns.iter().enumerate() {
        addrs.insert(ins.addr, i);
    }
    for (ei, e) in body.exceptions.iter().enumerate() {
        let _ = writeln!(
            s,
            "  exc#{ei} from={} to={} target={} type={} var={}",
            label_at(&addrs, body.code.len(), i64::from(e.from_offset)),
            label_at(&addrs, body.code.len(), i64::from(e.to_offset)),
            label_at(&addrs, body.code.len(), i64::from(e.target_offset)),
            multiname_text(pool, e.type_name),
            multiname_text(pool, e.variable_name)
        );
    }
    for (i, ins) in insns.iter().enumerate() {
        let ops = operands_text(pool, abc, ins, &addrs, body.code.len(), resolve_method);
        let _ = writeln!(s, "    {i}: 0x{:02x} {ops}", ins.byte);
    }
    let _ = writeln!(s, "  tail={tail}");
    s
}

pub(crate) fn dump_metadata(abc: &AbcFile, out: &mut String) {
    for (i, md) in abc.metadata.iter().enumerate() {
        let items: Vec<String> = md
            .items
            .iter()
            .map(|it| {
                format!(
                    "{}={}",
                    string_text(&abc.constant_pool, it.key),
                    string_text(&abc.constant_pool, it.value)
                )
            })
            .collect();
        let _ = writeln!(
            out,
            "metadata#{i} name={} items=[{}]",
            string_text(&abc.constant_pool, md.name),
            items.join(",")
        );
    }
}

pub(crate) fn method_ref(m: u32, labels: &[String]) -> String {
    idx_usize(m)
        .and_then(|i| labels.get(i))
        .map_or_else(|| format!("<bad-method#{m}>"), Clone::clone)
}

pub(crate) fn dump_scripts(abc: &AbcFile, labels: &[String], out: &mut String) {
    for (si, s) in abc.scripts.iter().enumerate() {
        let _ = writeln!(
            out,
            "script#{si} init={} traits={}",
            method_ref(s.init_method.as_u30(), labels),
            s.traits.len()
        );
        for (ti, t) in s.traits.iter().enumerate() {
            let _ = writeln!(
                out,
                "  trait#{ti} {}",
                trait_text(abc, t, &|m| method_ref(m, labels))
            );
        }
    }
}

pub(crate) fn dump_classes(abc: &AbcFile, labels: &[String], out: &mut String) {
    for (ci, (inst, cls)) in abc.instances.iter().zip(abc.classes.iter()).enumerate() {
        let name = multiname_text(&abc.constant_pool, inst.name);
        let sup = multiname_text(&abc.constant_pool, inst.super_name);
        let ifaces: Vec<String> = inst
            .interfaces
            .iter()
            .map(|i| multiname_text(&abc.constant_pool, *i))
            .collect();
        let prot = inst
            .protected_namespace
            .map_or_else(|| "-".to_owned(), |n| namespace_text(&abc.constant_pool, n));
        let _ = writeln!(
            out,
            "class#{ci} name={name} super={sup} sealed={} final={} iface={} prot={prot} ifaces=[{}]",
            inst.is_sealed,
            inst.is_final,
            inst.is_interface,
            ifaces.join(",")
        );
        for (ti, t) in inst.traits.iter().enumerate() {
            let _ = writeln!(
                out,
                "  itrait#{ti} {}",
                trait_text(abc, t, &|m| method_ref(m, labels))
            );
        }
        let _ = writeln!(
            out,
            "  cinit={} straits={}",
            method_ref(cls.init_method.as_u30(), labels),
            cls.traits.len()
        );
        for (ti, t) in cls.traits.iter().enumerate() {
            let _ = writeln!(
                out,
                "  strait#{ti} {}",
                trait_text(abc, t, &|m| method_ref(m, labels))
            );
        }
    }
}

pub(crate) fn dump_methods(
    abc: &AbcFile,
    order: &[u32],
    sigs: &[String],
    labels: &[String],
    bodies: &HashMap<u32, usize>,
    out: &mut String,
) {
    for (pos, &m) in order.iter().enumerate() {
        let lab = idx_usize(m)
            .and_then(|i| labels.get(i))
            .map_or_else(|| format!("<bad-method#{m}>"), Clone::clone);
        let sig = idx_usize(m)
            .and_then(|i| sigs.get(i))
            .map_or("-", |s| s.as_str());
        let _ = writeln!(out, "method#{pos} {lab}\n  sig {sig}");
        if let Some(&bi) = bodies.get(&m) {
            out.push_str(&body_text(abc, &abc.method_bodies[bi], &|t| {
                method_ref(t, labels)
            }));
        } else {
            let _ = writeln!(out, "  no-body");
        }
    }
}
