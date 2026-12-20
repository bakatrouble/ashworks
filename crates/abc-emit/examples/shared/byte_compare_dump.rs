//! Byte-level ABC comparison dumps: pool summaries and Ruffle section details.

pub fn pool_summary(pool: &ash_abc_core::ConstantPool) -> String {
    format!(
        "int={} uint={} double={} string={} ns={} nsset={} mn={}",
        pool.ints.len().saturating_sub(1),
        pool.uints.len().saturating_sub(1),
        pool.doubles.len().saturating_sub(1),
        pool.strings.len().saturating_sub(1),
        pool.namespaces.len().saturating_sub(1),
        pool.ns_sets.len().saturating_sub(1),
        pool.multinames.len().saturating_sub(1),
    )
}

pub fn string_head(pool: &ash_abc_core::ConstantPool, n: usize) -> Vec<String> {
    pool.strings
        .iter()
        .skip(1)
        .take(n)
        .map(|b| {
            String::from_utf8_lossy(b)
                .chars()
                .take(48)
                .collect::<String>()
                .replace('\n', "\\n")
        })
        .collect()
}

pub fn ns_list(pool: &ash_abc_core::ConstantPool) -> Vec<String> {
    pool.namespaces
        .iter()
        .skip(1)
        .map(|(kind, name)| {
            let uri = pool.strings.get(*name as usize).map_or_else(
                || format!("#{name}"),
                |b| String::from_utf8_lossy(b).into_owned(),
            );
            format!("{kind:#04x}:{uri:?}")
        })
        .collect()
}

pub fn mn_list(pool: &ash_abc_core::ConstantPool) -> Vec<String> {
    pool.multinames
        .iter()
        .skip(1)
        .map(|mn| format!("{mn:?}"))
        .collect()
}

pub fn body_summary(abc_bytes: &[u8]) -> String {
    let parsed = swf::avm2::read::Reader::new(abc_bytes).read();
    match parsed {
        Ok(f) => {
            let parts: Vec<String> = f
                .method_bodies
                .iter()
                .enumerate()
                .map(|(i, b)| {
                    let head: Vec<String> = b.code.iter().map(|x| format!("{x:02x}")).collect();
                    format!(
                        "m{i}->method{}:{}B[stack={} locals={} init={} maxscope={} {}]",
                        b.method.0,
                        b.code.len(),
                        b.max_stack,
                        b.num_locals,
                        b.init_scope_depth,
                        b.max_scope_depth,
                        head.join(" ")
                    )
                })
                .collect();
            format!("{} bodies: {}", parts.len(), parts.join(" "))
        }
        Err(e) => format!("ruffle decode failed: {e:?}"),
    }
}

pub fn ruffle_summary(abc_bytes: &[u8]) -> String {
    let parsed = swf::avm2::read::Reader::new(abc_bytes).read();
    let f = match parsed {
        Ok(f) => f,
        Err(e) => return format!("ruffle decode failed: {e:?}"),
    };
    summarize_ruffle_sections(&f)
}

pub fn summarize_ruffle_sections(f: &swf::avm2::types::AbcFile) -> String {
    use std::fmt::Write as _;
    use swf::avm2::types::{DefaultValue, Multiname};
    let pool = &f.constant_pool;
    // Ruffle's decoded pools are 0-based with no dummy slot: file index
    // `i` (1-based) lives at `vec[i - 1]`.
    let at_str = |i: u32| -> String {
        if i == 0 {
            return String::from("(0)");
        }
        pool.strings.get(i as usize - 1).map_or_else(
            || format!("#{i}"),
            |s| String::from_utf8_lossy(s).into_owned(),
        )
    };
    let str_at = |i: swf::avm2::types::Index<String>| -> String { at_str(i.0) };
    let ns_at = |i: swf::avm2::types::Index<swf::avm2::types::Namespace>| -> String {
        if i.0 == 0 {
            return String::from("(0)");
        }
        pool.namespaces.get(i.0 as usize - 1).map_or_else(
            || format!("#{i:?}"),
            |n| match n {
                swf::avm2::types::Namespace::Namespace(s) => format!("ns({})", str_at(*s)),
                swf::avm2::types::Namespace::Package(s) => format!("pkg({})", str_at(*s)),
                swf::avm2::types::Namespace::Private(s) => format!("priv({})", str_at(*s)),
                swf::avm2::types::Namespace::Protected(s) => format!("prot({})", str_at(*s)),
                swf::avm2::types::Namespace::StaticProtected(s) => format!("sprot({})", str_at(*s)),
                swf::avm2::types::Namespace::PackageInternal(s) => {
                    format!("pkgint({})", str_at(*s))
                }
                swf::avm2::types::Namespace::Explicit(s) => {
                    format!("explicit({})", str_at(*s))
                }
            },
        )
    };
    let mn_at = |i: swf::avm2::types::Index<Multiname>| -> String {
        if i.0 == 0 {
            return String::from("(0)");
        }
        pool.multinames.get(i.0 as usize - 1).map_or_else(
            || format!("#{i:?}"),
            |m| match m {
                Multiname::QName { namespace, name } => {
                    format!("{}:{}", ns_at(*namespace), str_at(*name))
                }
                _ => format!("{m:?}"),
            },
        )
    };
    let mut out = String::new();
    for (i, m) in f.methods.iter().enumerate() {
        let ret = if m.return_type.0 == 0 {
            String::from("(0)")
        } else {
            mn_at(m.return_type)
        };
        let flags = format!("{:?}", m.flags);
        let _ = write!(
            out,
            "\n      method{i} params={} ret={ret} flags={flags}",
            m.params.len()
        );
        for p in &m.params {
            let dv = match &p.default_value {
                Some(DefaultValue::Undefined) => " =undefined".to_string(),
                Some(v) => format!(" ={v:?}"),
                None => String::new(),
            };
            let _ = write!(out, " [{}:{dv}]", mn_at(p.kind));
        }
    }
    for (i, inst) in f.instances.iter().enumerate() {
        let _ = write!(
            out,
            "\n      instance{i} name={} super={} iinit=method{} sealed={} iface={}",
            mn_at(inst.name),
            mn_at(inst.super_name),
            inst.init_method.0,
            inst.is_sealed,
            inst.is_interface
        );
        for t in &inst.traits {
            let _ = write!(out, "\n        trait {} {:?}", mn_at(t.name), t.kind);
        }
    }
    for (i, s) in f.scripts.iter().enumerate() {
        let _ = write!(
            out,
            "\n      script{i} init=method{} traits={}",
            s.init_method.0,
            s.traits.len()
        );
        for t in &s.traits {
            let _ = write!(out, "\n        strait {} {:?}", mn_at(t.name), t.kind);
        }
    }
    out
}

pub fn nsset_list(pool: &ash_abc_core::ConstantPool) -> Vec<String> {
    pool.ns_sets
        .iter()
        .skip(1)
        .map(|set| {
            let parts: Vec<String> = set
                .iter()
                .map(|ns| {
                    pool.namespaces.get(*ns as usize).map_or_else(
                        || format!("#{ns}"),
                        |(kind, name)| {
                            let uri = pool.strings.get(*name as usize).map_or_else(
                                || format!("#{name}"),
                                |b| String::from_utf8_lossy(b).into_owned(),
                            );
                            format!("{kind:#04x}:{uri:?}")
                        },
                    )
                })
                .collect();
            format!("[{}]", parts.join(","))
        })
        .collect()
}
