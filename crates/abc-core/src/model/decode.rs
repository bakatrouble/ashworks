//! The one ABC decoder: bytes -> [`super::Abc`] (+ optional spans).

use super::{
    Abc, BodySpan, Class, Error, Exception, Instance, Metadata, Method, MethodBody, Script, Spans,
    Trait, ValueRef,
};
use crate::constant_pool::{ConstantPool, MINOR_WITH_DECIMAL};
use crate::reader::Reader;

const METHOD_HAS_OPTIONAL: u8 = 0x08;
const METHOD_HAS_PARAM_NAMES: u8 = 0x80;
const CLASS_FLAG_PROTECTED: u8 = 0x08;
const TRAIT_FLAG_METADATA: u8 = 0x04;

type DecResult<T> = Result<T, Error>;

trait ReadExt {
    fn u8(&mut self) -> DecResult<u8>;
    fn u16(&mut self) -> DecResult<u16>;
    fn u30(&mut self) -> DecResult<u32>;
}

impl ReadExt for Reader<'_> {
    fn u8(&mut self) -> DecResult<u8> {
        self.read_u8().map_err(Error::from)
    }
    fn u16(&mut self) -> DecResult<u16> {
        self.read_u16().map_err(Error::from)
    }
    fn u30(&mut self) -> DecResult<u32> {
        self.read_u30().map_err(Error::from)
    }
}

/// Decode one ABC file. Trailing bytes, truncated sections and bad
/// trait tags are errors, never panics.
///
/// # Errors
/// Any malformed input.
pub fn decode(bytes: &[u8]) -> DecResult<Abc> {
    Ok(decode_with_span_flag(bytes, None)?.0)
}

/// Decode one ABC file and also report section/body byte spans.
pub fn decode_with_spans(bytes: &[u8]) -> DecResult<(Abc, Spans)> {
    decode_with_span_flag(bytes, Some(()))
}

fn decode_with_span_flag(bytes: &[u8], want_spans: Option<()>) -> DecResult<(Abc, Spans)> {
    let mut r = Reader::new(bytes);
    let minor = r.u16()?;
    let major = r.u16()?;
    let pool_start = r.pos();
    let pool = ConstantPool::decode(&mut r, minor >= MINOR_WITH_DECIMAL).map_err(Error::from)?;
    let mut spans = Spans::default();
    if want_spans.is_some() {
        spans
            .sections
            .push(("pool".to_string(), pool_start, r.pos()));
    }

    let methods = decode_methods(&mut r, &mut spans, want_spans.is_some())?;
    let metadata = decode_metadata(&mut r, &mut spans, want_spans.is_some())?;
    let (instances, classes) = decode_instances(&mut r, &mut spans, want_spans.is_some())?;
    let scripts = decode_scripts(&mut r, &mut spans, want_spans.is_some())?;
    let bodies = decode_bodies(&mut r, minor, &mut spans, want_spans.is_some())?;
    if r.remaining() != 0 {
        return Err(Error::Decode(format!(
            "trailing {} bytes after method bodies",
            r.remaining()
        )));
    }
    Ok((
        Abc {
            minor,
            major,
            pool,
            methods,
            metadata,
            instances,
            classes,
            scripts,
            bodies,
        },
        spans,
    ))
}

fn section(spans: &mut Spans, on: bool, name: &str, start: usize, end: usize) {
    if on {
        spans.sections.push((name.to_string(), start, end));
    }
}

fn decode_methods(r: &mut Reader<'_>, spans: &mut Spans, on: bool) -> DecResult<Vec<Method>> {
    let count = r.u30()?;
    let start = r.pos();
    let mut methods = Vec::with_capacity(count.min(4096) as usize);
    for _ in 0..count {
        let param_count = r.u30()?;
        let return_type = r.u30()?;
        let mut params = Vec::with_capacity(param_count.min(256) as usize);
        for _ in 0..param_count {
            params.push(super::MultinameIdx(r.u30()?));
        }
        let name = super::StringIdx(r.u30()?);
        let flags = r.u8()?;
        let mut optional = Vec::new();
        if flags & METHOD_HAS_OPTIONAL != 0 {
            let optional_count = r.u30()?;
            for _ in 0..optional_count {
                let value = r.u30()?;
                let kind = r.u8()?;
                optional.push(ValueRef::new(value, kind));
            }
        }
        let mut param_names = Vec::new();
        if flags & METHOD_HAS_PARAM_NAMES != 0 {
            for _ in 0..param_count {
                param_names.push(super::StringIdx(r.u30()?));
            }
        }
        methods.push(Method {
            return_type: super::MultinameIdx(return_type),
            params,
            name,
            flags,
            optional,
            param_names,
        });
    }
    section(spans, on, "methods", start, r.pos());
    Ok(methods)
}

fn decode_metadata(r: &mut Reader<'_>, spans: &mut Spans, on: bool) -> DecResult<Vec<Metadata>> {
    let count = r.u30()?;
    let start = r.pos();
    let mut metadata = Vec::with_capacity(count.min(4096) as usize);
    for _ in 0..count {
        let name = super::StringIdx(r.u30()?);
        let value_count = r.u30()?;
        let mut keys = Vec::with_capacity(value_count.min(64) as usize);
        for _ in 0..value_count {
            keys.push(super::StringIdx(r.u30()?));
        }
        let mut values = Vec::with_capacity(value_count.min(64) as usize);
        for _ in 0..value_count {
            values.push(super::StringIdx(r.u30()?));
        }
        metadata.push(Metadata { name, keys, values });
    }
    section(spans, on, "metadata", start, r.pos());
    Ok(metadata)
}

fn decode_traits(r: &mut Reader<'_>) -> DecResult<Vec<Trait>> {
    let count = r.u30()?;
    let mut out = Vec::with_capacity(count.min(4096) as usize);
    for _ in 0..count {
        let name = super::MultinameIdx(r.u30()?);
        let kind = r.u8()?;
        let (slot_or_disp, target, value) = match kind & 0x0f {
            0x00 | 0x06 => {
                let slot_id = r.u30()?;
                let ty = r.u30()?;
                let value_index = r.u30()?;
                let value_kind = if value_index != 0 { r.u8()? } else { 0 };
                (slot_id, ty, ValueRef::new(value_index, value_kind))
            }
            0x01..=0x05 => {
                let disp = r.u30()?;
                let target = r.u30()?;
                (disp, target, ValueRef::default())
            }
            tag => {
                return Err(Error::Decode(format!("bad trait tag {tag}")));
            }
        };
        let metadata = if (kind >> 4) & TRAIT_FLAG_METADATA != 0 {
            let len = r.u30()?;
            if len > 0 {
                let mut md = Vec::with_capacity(len.min(256) as usize);
                for _ in 0..len {
                    md.push(super::MetadataIdx(r.u30()?));
                }
                Some(md)
            } else {
                None
            }
        } else {
            None
        };
        out.push(Trait {
            name,
            kind,
            slot_or_disp,
            target,
            value,
            metadata,
        });
    }
    Ok(out)
}

fn decode_instances(
    r: &mut Reader<'_>,
    spans: &mut Spans,
    on: bool,
) -> DecResult<(Vec<Instance>, Vec<Class>)> {
    let class_count = r.u30()?;
    let start = r.pos();
    let mut instances = Vec::with_capacity(class_count.min(4096) as usize);
    for _ in 0..class_count {
        let name = super::MultinameIdx(r.u30()?);
        let super_name = super::MultinameIdx(r.u30()?);
        let flags = r.u8()?;
        let (protected_ns, has_protected_ns) = if flags & CLASS_FLAG_PROTECTED != 0 {
            (super::NsIdx(r.u30()?), true)
        } else {
            (super::NsIdx::ZERO, false)
        };
        let interface_count = r.u30()?;
        let mut interfaces = Vec::with_capacity(interface_count.min(256) as usize);
        for _ in 0..interface_count {
            interfaces.push(super::MultinameIdx(r.u30()?));
        }
        let init_method = super::MethodIdx(r.u30()?);
        let traits = decode_traits(r)?;
        instances.push(Instance {
            name,
            super_name,
            flags,
            protected_ns,
            has_protected_ns,
            interfaces,
            init_method,
            traits,
        });
    }
    section(spans, on, "instances", start, r.pos());
    let qstart = r.pos();
    let mut classes = Vec::with_capacity(class_count.min(4096) as usize);
    for _ in 0..class_count {
        let init_method = super::MethodIdx(r.u30()?);
        let traits = decode_traits(r)?;
        classes.push(Class {
            init_method,
            traits,
        });
    }
    section(spans, on, "classes", qstart, r.pos());
    Ok((instances, classes))
}

fn decode_scripts(r: &mut Reader<'_>, spans: &mut Spans, on: bool) -> DecResult<Vec<Script>> {
    let count = r.u30()?;
    let start = r.pos();
    let mut scripts = Vec::with_capacity(count.min(4096) as usize);
    for _ in 0..count {
        let init_method = super::MethodIdx(r.u30()?);
        let traits = decode_traits(r)?;
        scripts.push(Script {
            init_method,
            traits,
        });
    }
    section(spans, on, "scripts", start, r.pos());
    Ok(scripts)
}

fn decode_bodies(
    r: &mut Reader<'_>,
    minor: u16,
    spans: &mut Spans,
    on: bool,
) -> DecResult<Vec<MethodBody>> {
    let count = r.u30()?;
    let start = r.pos();
    let mut bodies = Vec::with_capacity(count.min(4096) as usize);
    for _ in 0..count {
        let body_start = r.pos();
        let method = super::MethodIdx(r.u30()?);
        let max_stack = r.u30()?;
        let max_locals = r.u30()?;
        let init_scope_depth = r.u30()?;
        let max_scope_depth = r.u30()?;
        let code_len = r.u30()? as usize;
        let code_offset = r.pos();
        let code = r.read_bytes_owned(code_len).map_err(Error::from)?;
        let ex_count = r.u30()?;
        let mut exceptions = Vec::with_capacity(ex_count.min(64) as usize);
        for _ in 0..ex_count {
            let from_offset = r.u30()?;
            let to_offset = r.u30()?;
            let target_offset = r.u30()?;
            let type_name = super::MultinameIdx(r.u30()?);
            // `Decoder.decodeExceptions`: minor 15 has no variable-name field.
            let variable_name = if minor == 15 {
                super::MultinameIdx::ZERO
            } else {
                super::MultinameIdx(r.u30()?)
            };
            exceptions.push(Exception {
                from_offset,
                to_offset,
                target_offset,
                type_name,
                variable_name,
            });
        }
        let traits = decode_traits(r)?;
        if on {
            spans.bodies.push(BodySpan {
                offset: body_start,
                total_len: r.pos() - body_start,
                code_offset,
                code_len,
            });
        }
        bodies.push(MethodBody {
            method,
            max_stack,
            max_locals,
            init_scope_depth,
            max_scope_depth,
            code,
            exceptions,
            traits,
        });
    }
    section(spans, on, "bodies", start, r.pos());
    Ok(bodies)
}
