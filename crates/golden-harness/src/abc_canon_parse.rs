//! ABC parsing half of the canonicalizer: section readers producing
//! the [`crate::abc_canon::Abc`] structures (see that module for the
//! hash design). Mirrors `abc_canon_parse.py`.

#![allow(
    clippy::cast_possible_truncation,
    clippy::redundant_closure_for_method_calls,
    reason = "pool/string lengths are u30 fields bounded by the AVM2 encoding; Reader::s32/u30 as fn pointers tie the buffer lifetime"
)]

use crate::abc_canon::{
    Abc, BodyRaw, Class, Exc, Instance, Metadata, Method, Mn, Reader, Script, Trait,
};

fn read_pool<T: Clone>(
    r: &mut Reader<'_>,
    dummy: T,
    read_one: impl for<'r> Fn(&mut Reader<'r>) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    let count = r.u30()?;
    let mut vals = vec![dummy];
    for _ in 1..count {
        vals.push(read_one(r)?);
    }
    Ok(vals)
}

fn read_traits(r: &mut Reader<'_>) -> Result<Vec<Trait>, String> {
    let mut traits = Vec::new();
    for _ in 0..r.u30()? {
        let name = r.u30()?;
        let attr = r.u8()?;
        let kind = attr & 0x0f;
        let (a, b, val) = match kind {
            0 | 6 => {
                let a = r.u30()?;
                let b = r.u30()?;
                let vindex = r.u30()?;
                let val = if vindex != 0 {
                    Some((vindex, r.u8()?))
                } else {
                    None
                };
                (a, b, val)
            }
            1..=5 => (r.u30()?, r.u30()?, None),
            other => return Err(format!("bad trait kind {other}")),
        };
        let md = if attr & 0x40 != 0 {
            let mut v = Vec::new();
            for _ in 0..r.u30()? {
                v.push(r.u30()?);
            }
            v
        } else {
            Vec::new()
        };
        traits.push(Trait {
            name,
            attr,
            a,
            b,
            val,
            md,
        });
    }
    Ok(traits)
}

fn read_mn(r: &mut Reader<'_>) -> Result<Option<Mn>, String> {
    let kind = r.u8()?;
    let mn = match kind {
        0x07 | 0x09 | 0x0d | 0x0e => Mn {
            kind,
            a: r.u30()?,
            b: r.u30()?,
            params: Vec::new(),
        },
        0x0f | 0x10 | 0x1b | 0x1c => Mn {
            kind,
            a: r.u30()?,
            b: 0,
            params: Vec::new(),
        },
        0x11 | 0x12 => Mn {
            kind,
            a: 0,
            b: 0,
            params: Vec::new(),
        },
        0x1d => {
            let a = r.u30()?;
            let mut params = Vec::new();
            for _ in 0..r.u30()? {
                params.push(r.u30()?);
            }
            Mn {
                kind,
                a,
                b: 0,
                params,
            }
        }
        other => return Err(format!("bad multiname kind 0x{other:02x}")),
    };
    Ok(Some(mn))
}

fn read_method(r: &mut Reader<'_>) -> Result<Method, String> {
    let pc = r.u30()?;
    let ret = r.u30()?;
    let mut params = Vec::new();
    for _ in 0..pc {
        params.push(r.u30()?);
    }
    let name = r.u30()?;
    let flags = r.u8()?;
    let mut opt = Vec::new();
    if flags & 0x08 != 0 {
        for _ in 0..r.u30()? {
            opt.push((r.u30()?, r.u8()?));
        }
    }
    let mut pnames = Vec::new();
    if flags & 0x80 != 0 {
        for _ in 0..pc {
            pnames.push(r.u30()?);
        }
    }
    Ok(Method {
        ret,
        params,
        name,
        flags,
        opt,
        pnames,
    })
}

fn read_instance(r: &mut Reader<'_>) -> Result<Instance, String> {
    let name = r.u30()?;
    let sup = r.u30()?;
    let flags = r.u8()?;
    let prot = if flags & 0x08 != 0 {
        Some(r.u30()?)
    } else {
        None
    };
    let mut ifaces = Vec::new();
    for _ in 0..r.u30()? {
        ifaces.push(r.u30()?);
    }
    let iinit = r.u30()?;
    let traits = read_traits(r)?;
    Ok(Instance {
        name,
        sup,
        flags,
        prot,
        ifaces,
        iinit,
        traits,
    })
}

impl Abc {
    /// Parse one ABC image (the bytes after the DoABC name).
    pub(crate) fn parse(data: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(data);
        let minor = r.u16()?;
        let major = r.u16()?;
        let ints = read_pool(&mut r, 0i32, |rr| rr.s32())?;
        let uints = read_pool(&mut r, 0u32, |rr| rr.u30())?;
        let doubles = read_pool(&mut r, [0u8; 8], |rr| {
            let b = rr.take(8)?;
            Ok([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
        })?;
        let decimals = if minor >= 17 {
            read_pool(&mut r, [0u8; 16], |rr| {
                let b = rr.take(16)?;
                let mut out = [0u8; 16];
                out.copy_from_slice(b);
                Ok(out)
            })?
        } else {
            vec![[0u8; 16]]
        };
        let strings = read_pool(&mut r, Vec::new(), |rr| {
            let n = rr.u30()? as usize;
            Ok(rr.take(n)?.to_vec())
        })?;
        let namespaces = read_pool(&mut r, (0u8, 0u32), |rr| Ok((rr.u8()?, rr.u30()?)))?;
        let nssets = read_pool(&mut r, Vec::new(), |rr| {
            let mut v = Vec::new();
            for _ in 0..rr.u30()? {
                v.push(rr.u30()?);
            }
            Ok(v)
        })?;
        let multinames = read_pool(&mut r, None, read_mn)?;
        let mut methods = Vec::new();
        for _ in 0..r.u30()? {
            methods.push(read_method(&mut r)?);
        }
        let mut metadatas = Vec::new();
        for _ in 0..r.u30()? {
            let name = r.u30()?;
            let mut items = Vec::new();
            for _ in 0..r.u30()? {
                items.push((r.u30()?, r.u30()?));
            }
            metadatas.push(Metadata { name, items });
        }
        let mut instances = Vec::new();
        for _ in 0..r.u30()? {
            instances.push(read_instance(&mut r)?);
        }
        // One count covers both instances and classes (no second count).
        let mut classes = Vec::new();
        for _ in 0..instances.len() {
            let cinit = r.u30()?;
            classes.push(Class {
                cinit,
                traits: read_traits(&mut r)?,
            });
        }
        let mut scripts = Vec::new();
        for _ in 0..r.u30()? {
            let init = r.u30()?;
            scripts.push(Script {
                init,
                traits: read_traits(&mut r)?,
            });
        }
        let mut bodies = Vec::new();
        for _ in 0..r.u30()? {
            bodies.push(read_body(&mut r, minor)?);
        }
        if r.pos() != r.len() {
            return Err(format!("trailing {} bytes", r.len() - r.pos()));
        }
        Ok(Self {
            minor,
            major,
            ints,
            uints,
            doubles,
            decimals,
            strings,
            namespaces,
            nssets,
            multinames,
            methods,
            metadatas,
            instances,
            classes,
            scripts,
            bodies,
        })
    }
}

fn read_body(r: &mut Reader<'_>, minor: u16) -> Result<BodyRaw, String> {
    let method = r.u30()?;
    let max_stack = r.u30()?;
    let locals = r.u30()?;
    let init_scope = r.u30()?;
    let max_scope = r.u30()?;
    let code_len = r.u30()? as usize;
    let code = r.take(code_len)?.to_vec();
    let mut excs = Vec::new();
    for _ in 0..r.u30()? {
        let from = r.u30()?;
        let to = r.u30()?;
        let target = r.u30()?;
        let ty = r.u30()?;
        // `minor == 15` exceptions carry no variable-name field.
        let var = if minor == 15 { 0 } else { r.u30()? };
        excs.push(Exc {
            from,
            to,
            target,
            ty,
            var,
        });
    }
    let traits = read_traits(r)?;
    Ok(BodyRaw {
        method,
        max_stack,
        locals,
        init_scope,
        max_scope,
        code,
        excs,
        traits,
    })
}
