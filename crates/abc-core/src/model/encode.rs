//! Canonical encoder: [`super::Abc`] -> ABC bytes (minimal `u30`s
//! via the pool encoder; pool order preserved).

use super::{Abc, Error, Metadata, Method, Script, Trait};
use crate::reader::Writer;

fn enc_err(text: impl Into<String>) -> Error {
    Error::Encode(text.into())
}

/// Encode a model back to ABC bytes.
///
/// # Errors
/// Inconsistent hand-built models (mismatched parallel sections,
/// unknown trait tags, overlong optional lists).
pub fn encode(abc: &Abc) -> Result<Vec<u8>, Error> {
    let mut w = Writer::new();
    w.write_u16(abc.minor);
    w.write_u16(abc.major);
    abc.pool.encode(&mut w);
    encode_methods(&mut w, &abc.methods)?;
    encode_metadata(&mut w, &abc.metadata)?;
    encode_instances(&mut w, abc)?;
    encode_scripts(&mut w, &abc.scripts)?;
    encode_bodies(&mut w, abc)?;
    Ok(w.into_bytes())
}

fn count(w: &mut Writer, n: usize) -> Result<(), Error> {
    let n = u32::try_from(n).map_err(|_| enc_err("section count exceeds u30"))?;
    w.write_u30(n);
    Ok(())
}

fn encode_methods(w: &mut Writer, methods: &[Method]) -> Result<(), Error> {
    count(w, methods.len())?;
    for m in methods {
        if m.optional.len() > m.params.len() {
            return Err(enc_err("optional defaults exceed parameter count"));
        }
        if m.flags & 0x80 != 0 && m.param_names.len() != m.params.len() {
            return Err(enc_err("param_names length differs from parameter count"));
        }
        count(w, m.params.len())?;
        w.write_u30(m.return_type.raw());
        for &p in &m.params {
            w.write_u30(p.raw());
        }
        w.write_u30(m.name.raw());
        w.write_u8(m.flags);
        if m.flags & 0x08 != 0 {
            count(w, m.optional.len())?;
            for v in &m.optional {
                w.write_u30(v.index);
                w.write_u8(v.kind);
            }
        }
        if m.flags & 0x80 != 0 {
            for &name in &m.param_names {
                w.write_u30(name.raw());
            }
        }
    }
    Ok(())
}

fn encode_metadata(w: &mut Writer, metadata: &[Metadata]) -> Result<(), Error> {
    count(w, metadata.len())?;
    for md in metadata {
        if md.keys.len() != md.values.len() {
            return Err(enc_err("metadata keys/values length mismatch"));
        }
        w.write_u30(md.name.raw());
        count(w, md.keys.len())?;
        for &k in &md.keys {
            w.write_u30(k.raw());
        }
        for &v in &md.values {
            w.write_u30(v.raw());
        }
    }
    Ok(())
}

fn encode_traits(w: &mut Writer, traits: &[Trait]) -> Result<(), Error> {
    count(w, traits.len())?;
    for t in traits {
        w.write_u30(t.name.raw());
        w.write_u8(t.kind);
        match t.tag() {
            Some(super::TraitTag::Slot | super::TraitTag::Const) => {
                w.write_u30(t.slot_or_disp);
                w.write_u30(t.target);
                w.write_u30(t.value.index);
                if t.value.index != 0 {
                    w.write_u8(t.value.kind);
                }
            }
            Some(_) => {
                w.write_u30(t.slot_or_disp);
                w.write_u30(t.target);
            }
            None => return Err(enc_err(format!("bad trait tag {}", t.kind & 0x0f))),
        }
        if t.has_metadata() {
            let list = t.metadata.as_deref().unwrap_or(&[]);
            count(w, list.len())?;
            for &m in list {
                w.write_u30(m.raw());
            }
        }
    }
    Ok(())
}

fn encode_instances(w: &mut Writer, abc: &Abc) -> Result<(), Error> {
    count(w, abc.instances.len())?;
    for inst in &abc.instances {
        w.write_u30(inst.name.raw());
        w.write_u30(inst.super_name.raw());
        w.write_u8(inst.flags);
        if inst.has_protected_ns {
            w.write_u30(inst.protected_ns.raw());
        }
        count(w, inst.interfaces.len())?;
        for &i in &inst.interfaces {
            w.write_u30(i.raw());
        }
        w.write_u30(inst.init_method.raw());
        encode_traits(w, &inst.traits)?;
    }
    if abc.classes.len() != abc.instances.len() {
        return Err(enc_err("classes/instances length mismatch"));
    }
    for class in &abc.classes {
        w.write_u30(class.init_method.raw());
        encode_traits(w, &class.traits)?;
    }
    Ok(())
}

fn encode_scripts(w: &mut Writer, scripts: &[Script]) -> Result<(), Error> {
    count(w, scripts.len())?;
    for script in scripts {
        w.write_u30(script.init_method.raw());
        encode_traits(w, &script.traits)?;
    }
    Ok(())
}

fn encode_bodies(w: &mut Writer, abc: &Abc) -> Result<(), Error> {
    count(w, abc.bodies.len())?;
    for body in &abc.bodies {
        w.write_u30(body.method.raw());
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
            w.write_u30(ex.type_name.raw());
            if abc.minor != 15 {
                w.write_u30(ex.variable_name.raw());
            }
        }
        encode_traits(w, &body.traits)?;
    }
    Ok(())
}
