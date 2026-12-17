//! Fully-decoded ABC model (indices are the file's own, unmapped).

use crate::constant_pool::ConstantPool;
use crate::reader::Reader;

use super::{CLASS_FLAG_PROTECTED, METHOD_HAS_OPTIONAL, METHOD_HAS_PARAM_NAMES, MergeError};

#[derive(Clone, Debug)]
pub(crate) struct Method {
    pub(crate) return_type: u32,
    pub(crate) params: Vec<u32>,
    pub(crate) name: u32,
    pub(crate) flags: u8,
    pub(crate) optional: Vec<(u32, u8)>,
    pub(crate) param_names: Vec<u32>,
}

#[derive(Clone, Debug)]
pub(crate) struct Meta {
    pub(crate) name: u32,
    pub(crate) keys: Vec<u32>,
    pub(crate) values: Vec<u32>,
}

/// One trait: slot/const carry `value` (+ `value_kind` when `value != 0`);
/// method/getter/setter carry `disp_id` + method ref; class carries
/// `slot_id` + class ref; function carries `slot_id` + method ref.
#[derive(Clone, Debug)]
pub(crate) struct TraitRec {
    pub(crate) name: u32,
    pub(crate) kind: u8,
    pub(crate) slot_or_disp: u32,
    pub(crate) type_or_target: u32,
    pub(crate) value: u32,
    pub(crate) value_kind: u8,
    pub(crate) metadata: Option<Vec<u32>>,
}

#[derive(Clone, Debug)]
pub(crate) struct Instance {
    pub(crate) name: u32,
    pub(crate) super_name: u32,
    pub(crate) flags: u8,
    pub(crate) protected_ns: u32,
    pub(crate) has_protected_ns: bool,
    pub(crate) interfaces: Vec<u32>,
    pub(crate) iinit: u32,
    pub(crate) traits: Vec<TraitRec>,
}

#[derive(Clone, Debug)]
pub(crate) struct Class {
    pub(crate) cinit: u32,
    pub(crate) traits: Vec<TraitRec>,
}

#[derive(Clone, Debug)]
pub(crate) struct Script {
    pub(crate) init: u32,
    pub(crate) traits: Vec<TraitRec>,
}

#[derive(Clone, Debug)]
pub(crate) struct Exc {
    pub(crate) start: u32,
    pub(crate) end: u32,
    pub(crate) target: u32,
    pub(crate) type_name: u32,
    pub(crate) name: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct Body {
    pub(crate) method: u32,
    pub(crate) max_stack: u32,
    pub(crate) max_regs: u32,
    pub(crate) scope_depth: u32,
    pub(crate) max_scope: u32,
    pub(crate) code: Vec<u8>,
    pub(crate) exceptions: Vec<Exc>,
    pub(crate) traits: Vec<TraitRec>,
}

#[derive(Debug)]
pub(crate) struct Decoded {
    pub(crate) minor: u16,
    pub(crate) major: u16,
    pub(crate) pool: ConstantPool,
    /// 1-based f32-bits float pool entries (empty unless the
    /// version gates the section in; see `has_float_support`).
    pub(crate) floats: Vec<u32>,
    pub(crate) methods: Vec<Method>,
    pub(crate) metadata: Vec<Meta>,
    pub(crate) instances: Vec<Instance>,
    pub(crate) classes: Vec<Class>,
    pub(crate) scripts: Vec<Script>,
    pub(crate) bodies: Vec<Body>,
}

pub(crate) fn decode_traits(r: &mut Reader<'_>) -> Result<Vec<TraitRec>, MergeError> {
    let count = r.read_u30()?;
    let mut out = Vec::with_capacity(count.min(4096) as usize);
    for _ in 0..count {
        let name = r.read_u30()?;
        let kind = r.read_u8()?;
        let (slot_or_disp, type_or_target, value, value_kind) = match kind & 0x0f {
            0x00 | 0x06 => {
                let slot_id = r.read_u30()?;
                let ty = r.read_u30()?;
                let value = r.read_u30()?;
                let value_kind = if value != 0 { r.read_u8()? } else { 0 };
                (slot_id, ty, value, value_kind)
            }
            0x01..=0x05 => {
                let disp = r.read_u30()?;
                let target = r.read_u30()?;
                (disp, target, 0, 0)
            }
            tag => {
                return Err(MergeError::Decode(format!("bad trait tag {tag}")));
            }
        };
        let metadata = if (kind >> 4) & super::TRAIT_FLAG_METADATA != 0 {
            let len = r.read_u30()?;
            if len > 0 {
                let mut md = Vec::with_capacity(len.min(256) as usize);
                for _ in 0..len {
                    md.push(r.read_u30()?);
                }
                Some(md)
            } else {
                None
            }
        } else {
            None
        };
        out.push(TraitRec {
            name,
            kind,
            slot_or_disp,
            type_or_target,
            value,
            value_kind,
            metadata,
        });
    }
    Ok(out)
}

fn decode_methods(r: &mut Reader<'_>) -> Result<Vec<Method>, MergeError> {
    let mut methods = Vec::new();
    let method_count = r.read_u30()?;
    for _ in 0..method_count {
        let param_count = r.read_u30()?;
        let return_type = r.read_u30()?;
        let mut params = Vec::with_capacity(param_count.min(256) as usize);
        for _ in 0..param_count {
            params.push(r.read_u30()?);
        }
        let name = r.read_u30()?;
        let flags = r.read_u8()?;
        let mut optional = Vec::new();
        if flags & METHOD_HAS_OPTIONAL != 0 {
            let optional_count = r.read_u30()?;
            for _ in 0..optional_count {
                let value = r.read_u30()?;
                let kind = r.read_u8()?;
                optional.push((value, kind));
            }
        }
        let mut param_names = Vec::new();
        if flags & METHOD_HAS_PARAM_NAMES != 0 {
            for _ in 0..param_count {
                param_names.push(r.read_u30()?);
            }
        }
        methods.push(Method {
            return_type,
            params,
            name,
            flags,
            optional,
            param_names,
        });
    }
    Ok(methods)
}

fn decode_metadata(r: &mut Reader<'_>) -> Result<Vec<Meta>, MergeError> {
    let mut metadata = Vec::new();
    let metadata_count = r.read_u30()?;
    for _ in 0..metadata_count {
        let name = r.read_u30()?;
        let value_count = r.read_u30()?;
        let mut keys = Vec::with_capacity(value_count.min(64) as usize);
        for _ in 0..value_count {
            keys.push(r.read_u30()?);
        }
        let mut values = Vec::with_capacity(value_count.min(64) as usize);
        for _ in 0..value_count {
            values.push(r.read_u30()?);
        }
        metadata.push(Meta { name, keys, values });
    }
    Ok(metadata)
}

fn decode_instances(r: &mut Reader<'_>) -> Result<(Vec<Instance>, Vec<Class>), MergeError> {
    let class_count = r.read_u30()?;
    let mut instances = Vec::with_capacity(class_count.min(4096) as usize);
    for _ in 0..class_count {
        let name = r.read_u30()?;
        let super_name = r.read_u30()?;
        let flags = r.read_u8()?;
        let (protected_ns, has_protected_ns) = if flags & CLASS_FLAG_PROTECTED != 0 {
            (r.read_u30()?, true)
        } else {
            (0, false)
        };
        let interface_count = r.read_u30()?;
        let mut interfaces = Vec::with_capacity(interface_count.min(256) as usize);
        for _ in 0..interface_count {
            interfaces.push(r.read_u30()?);
        }
        let iinit = r.read_u30()?;
        let traits = decode_traits(r)?;
        instances.push(Instance {
            name,
            super_name,
            flags,
            protected_ns,
            has_protected_ns,
            interfaces,
            iinit,
            traits,
        });
    }
    let mut classes = Vec::with_capacity(class_count.min(4096) as usize);
    for _ in 0..class_count {
        let cinit = r.read_u30()?;
        let traits = decode_traits(r)?;
        classes.push(Class { cinit, traits });
    }
    Ok((instances, classes))
}

fn decode_scripts(r: &mut Reader<'_>) -> Result<Vec<Script>, MergeError> {
    let mut scripts = Vec::new();
    let script_count = r.read_u30()?;
    for _ in 0..script_count {
        let init = r.read_u30()?;
        let traits = decode_traits(r)?;
        scripts.push(Script { init, traits });
    }
    Ok(scripts)
}

fn decode_bodies(r: &mut Reader<'_>, minor: u16) -> Result<Vec<Body>, MergeError> {
    let mut bodies = Vec::new();
    let body_count = r.read_u30()?;
    for _ in 0..body_count {
        let method = r.read_u30()?;
        let max_stack = r.read_u30()?;
        let max_regs = r.read_u30()?;
        let scope_depth = r.read_u30()?;
        let max_scope = r.read_u30()?;
        let code_len = r.read_u30()? as usize;
        let code = r.read_bytes_owned(code_len)?;
        let ex_count = r.read_u30()?;
        let mut exceptions = Vec::with_capacity(ex_count.min(64) as usize);
        for _ in 0..ex_count {
            let start = r.read_u30()?;
            let end = r.read_u30()?;
            let target = r.read_u30()?;
            let type_name = r.read_u30()?;
            // `Decoder.decodeExceptions`: minor 15 has no variable-name field.
            let name = if minor == 15 { 0 } else { r.read_u30()? };
            exceptions.push(Exc {
                start,
                end,
                target,
                type_name,
                name,
            });
        }
        let traits = decode_traits(r)?;
        bodies.push(Body {
            method,
            max_stack,
            max_regs,
            scope_depth,
            max_scope,
            code,
            exceptions,
            traits,
        });
    }
    Ok(bodies)
}

pub(crate) fn decode_one(buf: &[u8]) -> Result<Decoded, MergeError> {
    let mut r = Reader::new(buf);
    let minor = r.read_u16()?;
    let major = r.read_u16()?;
    let has_decimal = minor >= crate::constant_pool::MINOR_WITH_DECIMAL;
    let has_float = crate::constant_pool::has_float_support(major, minor);
    let (pool, floats) = ConstantPool::decode_with_floats(&mut r, has_decimal, has_float)?;

    let methods = decode_methods(&mut r)?;
    let metadata = decode_metadata(&mut r)?;
    let (instances, classes) = decode_instances(&mut r)?;
    let scripts = decode_scripts(&mut r)?;
    let bodies = decode_bodies(&mut r, minor)?;
    if r.remaining() != 0 {
        return Err(MergeError::Decode(format!(
            "trailing {} bytes after method bodies",
            r.remaining()
        )));
    }
    Ok(Decoded {
        minor,
        major,
        pool,
        floats,
        methods,
        metadata,
        instances,
        classes,
        scripts,
        bodies,
    })
}
