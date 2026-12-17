//! Structured-model encoder: canonical ABC bytes from an
//! [`super::Abc`] model (see the module-level round-trip notes).

use super::{Abc, Error, Metadata, Method, Script, Trait};
use crate::reader::Writer;

fn encode_err(text: impl Into<String>) -> Error {
    Error::Encode(text.into())
}

/// Encode a structured model back to ABC bytes (canonical form).
/// Inconsistent hand-built models (mismatched parallel sections,
/// unknown trait tags, overlong optional lists) are `Err`s.
pub fn encode_abc(abc: &Abc) -> Result<Vec<u8>, Error> {
    let mut w = Writer::new();
    w.write_u16(abc.minor);
    w.write_u16(abc.major);
    // Float section is written iff the version gates it in
    // (FFDec `ABC.java` write side mirrors the read gate).
    if crate::constant_pool::has_float_support(abc.major, abc.minor) {
        abc.pool.encode_with_floats(&mut w, &abc.floats);
    } else {
        abc.pool.encode(&mut w);
    }
    encode_methods(&mut w, &abc.methods)?;
    encode_metadata(&mut w, &abc.metadata)?;
    encode_instances(&mut w, abc)?;
    encode_scripts(&mut w, &abc.scripts)?;
    encode_bodies(&mut w, abc)?;
    Ok(w.into_inner())
}

fn count(w: &mut Writer, n: usize) -> Result<(), Error> {
    let n = u32::try_from(n).map_err(|_| encode_err("section count exceeds u30"))?;
    w.write_u30(n);
    Ok(())
}

fn encode_methods(w: &mut Writer, methods: &[Method]) -> Result<(), Error> {
    count(w, methods.len())?;
    for m in methods {
        if m.optional.len() > m.params.len() {
            return Err(encode_err("optional defaults exceed parameter count"));
        }
        if m.flags & 0x80 != 0 && m.param_names.len() != m.params.len() {
            return Err(encode_err(
                "param_names length differs from parameter count",
            ));
        }
        count(w, m.params.len())?;
        w.write_u30(m.return_type);
        for &p in &m.params {
            w.write_u30(p);
        }
        w.write_u30(m.name);
        w.write_u8(m.flags);
        if m.flags & 0x08 != 0 {
            count(w, m.optional.len())?;
            for &(value, kind) in &m.optional {
                w.write_u30(value);
                w.write_u8(kind);
            }
        }
        if m.flags & 0x80 != 0 {
            for &name in &m.param_names {
                w.write_u30(name);
            }
        }
    }
    Ok(())
}

fn encode_metadata(w: &mut Writer, metadata: &[Metadata]) -> Result<(), Error> {
    count(w, metadata.len())?;
    for md in metadata {
        if md.keys.len() != md.values.len() {
            return Err(encode_err("metadata keys/values length mismatch"));
        }
        w.write_u30(md.name);
        count(w, md.keys.len())?;
        for &k in &md.keys {
            w.write_u30(k);
        }
        for &v in &md.values {
            w.write_u30(v);
        }
    }
    Ok(())
}

fn encode_traits(w: &mut Writer, traits: &[Trait]) -> Result<(), Error> {
    count(w, traits.len())?;
    for t in traits {
        w.write_u30(t.name);
        w.write_u8(t.kind);
        match t.tag() {
            0x00 | 0x06 => {
                w.write_u30(t.slot_or_disp);
                w.write_u30(t.type_or_target);
                w.write_u30(t.value);
                if t.value != 0 {
                    w.write_u8(t.value_kind);
                }
            }
            0x01..=0x05 => {
                w.write_u30(t.slot_or_disp);
                w.write_u30(t.type_or_target);
            }
            tag => return Err(encode_err(format!("bad trait tag {tag}"))),
        }
        if t.has_metadata() {
            let list = t.metadata.as_deref().unwrap_or(&[]);
            count(w, list.len())?;
            for &m in list {
                w.write_u30(m);
            }
        }
    }
    Ok(())
}

fn encode_instances(w: &mut Writer, abc: &Abc) -> Result<(), Error> {
    count(w, abc.instances.len())?;
    for inst in &abc.instances {
        w.write_u30(inst.name);
        w.write_u30(inst.super_name);
        w.write_u8(inst.flags);
        if inst.has_protected_ns {
            w.write_u30(inst.protected_ns);
        }
        count(w, inst.interfaces.len())?;
        for &i in &inst.interfaces {
            w.write_u30(i);
        }
        w.write_u30(inst.init_method);
        encode_traits(w, &inst.traits)?;
    }
    // The classes section shares the instance count (no second
    // count field on the wire).
    if abc.classes.len() != abc.instances.len() {
        return Err(encode_err("classes/instances length mismatch"));
    }
    for class in &abc.classes {
        w.write_u30(class.init_method);
        encode_traits(w, &class.traits)?;
    }
    Ok(())
}

fn encode_scripts(w: &mut Writer, scripts: &[Script]) -> Result<(), Error> {
    count(w, scripts.len())?;
    for script in scripts {
        w.write_u30(script.init_method);
        encode_traits(w, &script.traits)?;
    }
    Ok(())
}

fn encode_bodies(w: &mut Writer, abc: &Abc) -> Result<(), Error> {
    count(w, abc.bodies.len())?;
    for body in &abc.bodies {
        w.write_u30(body.method);
        w.write_u30(body.max_stack);
        w.write_u30(body.max_locals);
        w.write_u30(body.init_scope_depth);
        w.write_u30(body.max_scope_depth);
        count(w, body.code.len())?;
        w.write_bytes(&body.code);
        count(w, body.exceptions.len())?;
        for ex in &body.exceptions {
            w.write_u30(ex.from_offset);
            w.write_u30(ex.to_offset);
            w.write_u30(ex.target_offset);
            w.write_u30(ex.type_name);
            if abc.minor != 15 {
                w.write_u30(ex.variable_name);
            }
        }
        encode_traits(w, &body.traits)?;
    }
    Ok(())
}
