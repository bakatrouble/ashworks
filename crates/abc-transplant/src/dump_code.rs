// SPDX-License-Identifier: LGPL-3.0-or-later
//! Symbolic dump code rendering: bodies, instructions, sections.
use crate::codec::{decode, insn_width};
use crate::opcodes::Pool;
use std::collections::HashMap;
use std::fmt::Write as _;
use swf::avm2::types::{AbcFile, ConstantPool, Index};

pub(crate) fn body_text(
    pool: &ConstantPool,
    abc: &AbcFile,
    body: &swf::avm2::types::MethodBody,
    resolve_method: &dyn Fn(u32) -> String,
    class_names: &[String],
) -> String {
    let mut s = format!(
        "  body stack={} locals={} init_scope={} max_scope={}",
        body.max_stack, body.num_locals, body.init_scope_depth, body.max_scope_depth
    );
    let model = decode(&body.code, abc.minor_version);
    let mut addr_to_idx: HashMap<i64, usize> = HashMap::new();
    for (i, ins) in model.insns.iter().enumerate() {
        addr_to_idx.insert(ins.addr, i);
    }
    let end = i64::try_from(body.code.len()).unwrap_or(i64::MAX);
    addr_to_idx.insert(end, model.insns.len());
    for (ei, e) in body.exceptions.iter().enumerate() {
        let _ = writeln!(
            s,
            "  exc#{ei} from={} to={} target={} type={} var={}",
            off_idx(&addr_to_idx, i64::from(e.from_offset)),
            off_idx(&addr_to_idx, i64::from(e.to_offset)),
            off_idx(&addr_to_idx, i64::from(e.target_offset)),
            crate::dump_pool::mn_text(pool, e.type_name),
            crate::dump_pool::mn_text(pool, e.variable_name)
        );
    }
    for (i, ins) in model.insns.iter().enumerate() {
        let _ = writeln!(
            s,
            "    {i}: {:02x} {}",
            ins.op,
            insn_text(pool, ins, &addr_to_idx, resolve_method, class_names)
        );
    }
    let _ = writeln!(s, "  tail={}", model.tail.len());
    s
}

pub(crate) fn off_idx(map: &HashMap<i64, usize>, addr: i64) -> String {
    map.get(&addr)
        .map_or_else(|| format!("B{addr}"), |i| format!("I{i}"))
}

pub(crate) fn insn_text(
    pool: &ConstantPool,
    ins: &crate::codec::CodeIns,
    addr_to_idx: &HashMap<i64, usize>,
    resolve_method: &dyn Fn(u32) -> String,
    class_names: &[String],
) -> String {
    let mut parts: Vec<String> = Vec::new();
    if ins.op == abc::op::OP_LOOKUPSWITCH {
        for (k, o) in ins.ops.iter().enumerate() {
            if k == 1 {
                parts.push(format!("{}", o.value));
            } else if k == 0 || k >= 2 {
                let t = ins.addr + i64::from(crate::cast::wrap_i32(o.value));
                parts.push(off_idx(addr_to_idx, t));
            } else {
                parts.push(format!("{}", o.value));
            }
        }
        return parts.join(" ");
    }
    let branch = (abc::op::OP_IFNLT..=abc::op::OP_IFSTRICTNE).contains(&ins.op);
    for o in &ins.ops {
        if branch && o.width == crate::opcodes::Width::S24 {
            let w = crate::cast::to_i64(insn_width(ins));
            let t = ins.addr + w + i64::from(crate::cast::wrap_i32(o.value));
            parts.push(off_idx(addr_to_idx, t));
        } else {
            parts.push(op_text(pool, o, resolve_method, class_names));
        }
    }
    parts.join(" ")
}

pub(crate) fn op_text(
    pool: &ConstantPool,
    o: &crate::codec::CodeOp,
    resolve_method: &dyn Fn(u32) -> String,
    class_names: &[String],
) -> String {
    match o.pool {
        Pool::Raw | Pool::Unsupported => format!("{}", o.value),
        Pool::String => crate::dump_pool::str_text(pool, Index::new(o.value)),
        Pool::Int => format!("int:{}", crate::dump_pool::int_at(&pool.ints, o.value)),
        Pool::UInt => format!("uint:{}", crate::dump_pool::uint_at(&pool.uints, o.value)),
        Pool::Double => format!(
            "double:{}",
            crate::dump_pool::double_at(&pool.doubles, o.value)
        ),
        Pool::Namespace => crate::dump_pool::ns_text(pool, Index::new(o.value)),
        Pool::Multiname => crate::dump_pool::mn_text(pool, Index::new(o.value)),
        Pool::Method => resolve_method(o.value),
        Pool::Class => crate::dump_pool::idx_usize(o.value)
            .and_then(|i| class_names.get(i))
            .map_or_else(|| format!("<bad-class#{}>", o.value), Clone::clone),
    }
}

pub(crate) fn dump_methods(
    abc: &AbcFile,
    order: &[u32],
    sigs: &[String],
    method_label: &[String],
    body_by_method: &HashMap<u32, usize>,
    class_names: &[String],
    out: &mut String,
) {
    for (pos, &m) in order.iter().enumerate() {
        let lab = crate::dump_pool::idx_usize(m)
            .and_then(|i| method_label.get(i))
            .map_or_else(|| format!("<bad-method#{m}>"), Clone::clone);
        let sig = crate::dump_pool::idx_usize(m)
            .and_then(|i| sigs.get(i))
            .map_or("-", |s| s.as_str())
            .to_string();
        let _ = writeln!(out, "method#{pos} {lab}\n  sig {sig}");
        if let Some(&bi) = body_by_method.get(&m) {
            let body = &abc.method_bodies[bi];
            let txt = body_text(
                &abc.constant_pool,
                abc,
                body,
                &|t| {
                    crate::dump_pool::idx_usize(t)
                        .and_then(|i| method_label.get(i))
                        .map_or_else(|| format!("<bad-method#{t}>"), Clone::clone)
                },
                class_names,
            );
            out.push_str(&txt);
        } else {
            out.push_str("  no-body");
        }
    }
}

pub(crate) fn dump_scripts(abc: &AbcFile, method_label: &[String], out: &mut String) {
    for (si, s) in abc.scripts.iter().enumerate() {
        let init = crate::dump_pool::method_ref(s.init_method.as_u30(), method_label);
        let _ = writeln!(out, "script#{si} init={init} traits={}", s.traits.len());
        for (ti, t) in s.traits.iter().enumerate() {
            let _ = writeln!(
                out,
                "  trait#{ti} {}",
                crate::dump_pool::trait_text(&abc.constant_pool, t, method_label)
            );
        }
    }
}

pub(crate) fn dump_classes(abc: &AbcFile, method_label: &[String], out: &mut String) {
    for (ci, (inst, cls)) in abc.instances.iter().zip(abc.classes.iter()).enumerate() {
        let name = crate::dump_pool::mn_text(&abc.constant_pool, inst.name);
        let sup = crate::dump_pool::mn_text(&abc.constant_pool, inst.super_name);
        let ifaces: Vec<String> = inst
            .interfaces
            .iter()
            .map(|i| crate::dump_pool::mn_text(&abc.constant_pool, *i))
            .collect();
        let prot = inst.protected_namespace.map_or("-".to_string(), |n| {
            crate::dump_pool::ns_text(&abc.constant_pool, n)
        });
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
                crate::dump_pool::trait_text(&abc.constant_pool, t, method_label)
            );
        }
        let cinit = crate::dump_pool::method_ref(cls.init_method.as_u30(), method_label);
        let _ = writeln!(out, "  cinit={cinit} straits={}", cls.traits.len());
        for (ti, t) in cls.traits.iter().enumerate() {
            let _ = writeln!(
                out,
                "  strait#{ti} {}",
                crate::dump_pool::trait_text(&abc.constant_pool, t, method_label)
            );
        }
    }
}
