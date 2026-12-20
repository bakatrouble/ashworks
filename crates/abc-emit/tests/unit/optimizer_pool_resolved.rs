//! Resolved-value rendering helpers for the pool-cleanup tests
//! (`optimizer_pool`): every enumerated site rendered through its
//! pool family, so optimized-vs-unoptimized equality is decode-back
//! behavioral equivalence evidence.

use ash_abc_core::constant_pool::{C_DOUBLE, C_INTEGER, C_UTF8, ConstantPool, Multiname};
use ash_abc_core::optimizer::file::decode_abc_ir;
use ash_abc_core::structured::{Trait, decode_abc};

fn str_at(pool: &ConstantPool, i: u32) -> String {
    pool.strings.get(i as usize).map_or_else(
        || "<oob>".to_string(),
        |b| String::from_utf8_lossy(b).into_owned(),
    )
}
fn ns_str(pool: &ConstantPool, i: u32) -> String {
    if i == 0 {
        return "<ns0>".to_string();
    }
    pool.namespaces.get(i as usize).map_or_else(
        || "<oob>".to_string(),
        |(k, n)| format!("ns{k}:{}", str_at(pool, *n)),
    )
}
fn mn_str(pool: &ConstantPool, i: u32, depth: u32) -> String {
    if i == 0 || depth > 8 {
        return format!("<mn{i}>");
    }
    let set = |set: u32| {
        pool.ns_sets.get(set as usize).map_or_else(
            || "<oob>".to_string(),
            |v| {
                v.iter()
                    .map(|&n| ns_str(pool, n))
                    .collect::<Vec<_>>()
                    .join("|")
            },
        )
    };
    match pool.multinames.get(i as usize) {
        Some(Multiname::QName { ns, name } | Multiname::QNameA { ns, name }) => {
            format!("{}::{}", ns_str(pool, *ns), str_at(pool, *name))
        }
        Some(Multiname::RTQName { name }) => format!("rtq:{}", str_at(pool, *name)),
        Some(Multiname::RTQNameA { name }) => format!("rtqa:{}", str_at(pool, *name)),
        Some(Multiname::RTQNameL) => "<rtql>".to_string(),
        Some(Multiname::RTQNameLA) => "<rtqla>".to_string(),
        Some(Multiname::Multiname { name, ns_set }) => {
            format!("{}@{{{}}}", str_at(pool, *name), set(*ns_set))
        }
        Some(Multiname::MultinameA { name, ns_set }) => {
            format!("{}a@{{{}}}", str_at(pool, *name), set(*ns_set))
        }
        Some(Multiname::MultinameL { ns_set }) => format!("@{{{}}}", set(*ns_set)),
        Some(Multiname::MultinameLA { ns_set }) => format!("a@{{{}}}", set(*ns_set)),
        Some(Multiname::TypeName { name, params }) => {
            let ps: Vec<String> = params.iter().map(|&x| mn_str(pool, x, depth + 1)).collect();
            format!("{}<{}>", mn_str(pool, *name, depth + 1), ps.join(","))
        }
        None => "<oob>".to_string(),
    }
}
fn val_str(pool: &ConstantPool, v: u32, kind: u8) -> String {
    if v == 0 {
        return "<absent>".to_string();
    }
    match kind {
        C_UTF8 => str_at(pool, v),
        C_INTEGER => pool.ints.get(v as usize).map_or("?".into(), i32::to_string),
        4 => pool
            .uints
            .get(v as usize)
            .map_or("?".into(), u32::to_string),
        C_DOUBLE => pool
            .doubles
            .get(v as usize)
            .map_or("?".into(), |x| f64::from_bits(*x).to_string()),
        5 | 8 | 0x16 | 0x17 | 0x18 | 0x19 | 0x1a => ns_str(pool, v),
        7 | 9 | 0x0d | 0x0e | 0x1d => mn_str(pool, v, 0),
        0x15 => format!("<nsset{v}>"),
        _ => format!("<v{v}k{kind}>"),
    }
}
fn trait_str(pool: &ConstantPool, t: &Trait) -> String {
    let target = if matches!(t.tag(), 0 | 6) {
        mn_str(pool, t.type_or_target, 0)
    } else {
        t.type_or_target.to_string()
    };
    format!(
        "{}#{}#{}#{}#{}",
        mn_str(pool, t.name, 0),
        t.tag(),
        t.slot_or_disp,
        target,
        val_str(pool, t.value, t.value_kind)
    )
}

/// Resolved-value rendering of a whole file: every enumerated site
/// rendered through its pool family, so optimized-vs-unoptimized
/// equality here is decode-back behavioral equivalence evidence.
pub(crate) fn resolved(bytes: &[u8]) -> Vec<String> {
    let abc = decode_abc(bytes).expect("structured");
    let (_, irs) = decode_abc_ir(bytes).expect("ir");
    let p = &abc.pool;
    let mut out = Vec::new();
    for m in &abc.methods {
        let opt: Vec<String> = m.optional.iter().map(|&(v, k)| val_str(p, v, k)).collect();
        out.push(format!(
            "m:{}|{}|{}|{}|{:?}|{:?}",
            mn_str(p, m.return_type, 0),
            m.params
                .iter()
                .map(|&x| mn_str(p, x, 0))
                .collect::<Vec<_>>()
                .join(","),
            str_at(p, m.name),
            m.flags,
            opt,
            m.param_names
                .iter()
                .map(|&x| str_at(p, x))
                .collect::<Vec<_>>()
        ));
    }
    for md in &abc.metadata {
        out.push(format!(
            "md:{}|{:?}|{:?}",
            str_at(p, md.name),
            md.keys.iter().map(|&x| str_at(p, x)).collect::<Vec<_>>(),
            md.values.iter().map(|&x| str_at(p, x)).collect::<Vec<_>>()
        ));
    }
    let traits = |ts: &[Trait]| {
        ts.iter()
            .map(|t| trait_str(p, t))
            .collect::<Vec<_>>()
            .join(";")
    };
    for i in &abc.instances {
        out.push(format!(
            "i:{}|{}|{}|{}|{}|{}",
            mn_str(p, i.name, 0),
            mn_str(p, i.super_name, 0),
            if i.has_protected_ns {
                ns_str(p, i.protected_ns)
            } else {
                String::new()
            },
            i.interfaces
                .iter()
                .map(|&x| mn_str(p, x, 0))
                .collect::<Vec<_>>()
                .join(","),
            i.init_method,
            traits(&i.traits)
        ));
    }
    for c in &abc.classes {
        out.push(format!("c:{}|{}", c.init_method, traits(&c.traits)));
    }
    for sc in &abc.scripts {
        out.push(format!("s:{}|{}", sc.init_method, traits(&sc.traits)));
    }
    for (body, ir) in abc.bodies.iter().zip(&irs) {
        for e in &body.exceptions {
            out.push(format!(
                "e:{}|{}",
                mn_str(p, e.type_name, 0),
                mn_str(p, e.variable_name, 0)
            ));
        }
        out.push(format!("b:{}|{}", body.method, traits(&body.traits)));
        for ins in &ir.instrs {
            let dbg = ins.debug.map_or_else(String::new, |d| str_at(p, d.name));
            let a = ins.a();
            // Render the first operand through its actual pool family
            // (other families' same-numbered entries are irrelevant).
            let operand = match ins.op {
                0x2c | 0x06 | 0xf1 => str_at(p, a),
                0x2d => p.ints.get(a as usize).map_or("?".into(), i32::to_string),
                0x2e => p.uints.get(a as usize).map_or("?".into(), u32::to_string),
                0x2f => p
                    .doubles
                    .get(a as usize)
                    .map_or("?".into(), |x| f64::from_bits(*x).to_string()),
                0x31 => ns_str(p, a),
                0x04 | 0x05 | 0x45 | 0x46 | 0x4a | 0x4c | 0x4e | 0x4f | 0x59 | 0x5d | 0x5e
                | 0x5f | 0x60 | 0x61 | 0x66 | 0x68 | 0x6a | 0x80 | 0x86 | 0xb2 => mn_str(p, a, 0),
                _ => String::new(),
            };
            out.push(format!(
                "{:02x}:{:?}:{}:{}",
                ins.op, ins.operands, dbg, operand
            ));
        }
    }
    out
}
