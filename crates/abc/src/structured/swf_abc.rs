//! `Abc` <-> `swf::avm2::types::AbcFile` conversion entry points
//! (pool/multiname/namespace/default/trait helpers live in
//! [`super::swf`]).

use super::swf::{
    conv_err, default_from_pair, default_to_pair, pool_from_swf, pool_to_swf, trait_from_swf,
    trait_to_swf,
};
use super::{Abc, Class, Error, Exception, Instance, Metadata, Method, MethodBody, Script};
use swf::avm2::types::{
    AbcFile as SwfAbcFile, Class as SwfClass, DefaultValue, Exception as SwfException, Index,
    Instance as SwfInstance, Metadata as SwfMetadata, MetadataItem, Method as SwfMethod,
    MethodBody as SwfBody, MethodFlags, MethodParam, Script as SwfScript,
};

impl Abc {
    /// Convert to the `swf` crate's structured ABC. Fails when the
    /// model carries a decimal or float pool (no `swf`
    /// representation) or a kind byte outside the mappings above.
    pub fn to_swf_abc(&self) -> Result<SwfAbcFile, Error> {
        if let Some(decimals) = &self.pool.decimals
            && decimals.len() > 1
        {
            return Err(conv_err(
                "decimal pool cannot be represented in swf::avm2::types::ConstantPool",
            ));
        }
        if self.floats.len() > 1 {
            return Err(conv_err(
                "float pool cannot be represented in swf::avm2::types::ConstantPool",
            ));
        }
        let mut methods: Vec<SwfMethod> = Vec::with_capacity(self.methods.len());
        for m in &self.methods {
            methods.push(method_to_swf(m)?);
        }
        let bodies = bodies_to_swf(&self.bodies)?;
        for (bi, body) in bodies.iter().enumerate() {
            if let Some(slot) = usize::try_from(body.method.as_u30())
                .ok()
                .and_then(|i| methods.get_mut(i))
                && slot.body.is_none()
            {
                slot.body = Some(Index::new(u32::try_from(bi).unwrap_or(u32::MAX)));
            }
        }
        Ok(SwfAbcFile {
            minor_version: self.minor,
            major_version: self.major,
            constant_pool: pool_to_swf(&self.pool)?,
            methods,
            metadata: metadata_to_swf(&self.metadata)?,
            instances: self
                .instances
                .iter()
                .map(instance_to_swf)
                .collect::<Result<Vec<_>, Error>>()?,
            classes: self
                .classes
                .iter()
                .map(|c| -> Result<SwfClass, Error> {
                    Ok(SwfClass {
                        init_method: Index::new(c.init_method),
                        traits: c
                            .traits
                            .iter()
                            .map(trait_to_swf)
                            .collect::<Result<Vec<_>, Error>>()?,
                    })
                })
                .collect::<Result<Vec<_>, Error>>()?,
            scripts: self
                .scripts
                .iter()
                .map(|s| -> Result<SwfScript, Error> {
                    Ok(SwfScript {
                        init_method: Index::new(s.init_method),
                        traits: s
                            .traits
                            .iter()
                            .map(trait_to_swf)
                            .collect::<Result<Vec<_>, Error>>()?,
                    })
                })
                .collect::<Result<Vec<_>, Error>>()?,
            method_bodies: bodies,
        })
    }

    /// Convert from the `swf` crate's structured ABC. Always
    /// succeeds for well-typed inputs except non-trailing parameter
    /// defaults (not representable as an optional suffix).
    pub fn from_swf_abc(abc: &SwfAbcFile) -> Result<Self, Error> {
        Ok(Self {
            minor: abc.minor_version,
            major: abc.major_version,
            pool: pool_from_swf(&abc.constant_pool),
            // The `swf` crate pool has no float section.
            floats: Vec::new(),
            methods: abc
                .methods
                .iter()
                .map(method_from_swf)
                .collect::<Result<Vec<_>, Error>>()?,
            metadata: abc
                .metadata
                .iter()
                .map(|md| Metadata {
                    name: md.name.as_u30(),
                    keys: md.items.iter().map(|it| it.key.as_u30()).collect(),
                    values: md.items.iter().map(|it| it.value.as_u30()).collect(),
                })
                .collect(),
            instances: abc.instances.iter().map(instance_from_swf).collect(),
            classes: abc
                .classes
                .iter()
                .map(|c| Class {
                    init_method: c.init_method.as_u30(),
                    traits: c.traits.iter().map(trait_from_swf).collect(),
                })
                .collect(),
            scripts: abc
                .scripts
                .iter()
                .map(|s| Script {
                    init_method: s.init_method.as_u30(),
                    traits: s.traits.iter().map(trait_from_swf).collect(),
                })
                .collect(),
            bodies: abc
                .method_bodies
                .iter()
                .map(|b| MethodBody {
                    method: b.method.as_u30(),
                    max_stack: b.max_stack,
                    max_locals: b.num_locals,
                    init_scope_depth: b.init_scope_depth,
                    max_scope_depth: b.max_scope_depth,
                    code: b.code.clone(),
                    exceptions: b
                        .exceptions
                        .iter()
                        .map(|e| Exception {
                            from_offset: e.from_offset,
                            to_offset: e.to_offset,
                            target_offset: e.target_offset,
                            type_name: e.type_name.as_u30(),
                            variable_name: e.variable_name.as_u30(),
                        })
                        .collect(),
                    traits: b.traits.iter().map(trait_from_swf).collect(),
                })
                .collect(),
        })
    }
}

fn method_to_swf(m: &Method) -> Result<SwfMethod, Error> {
    if m.optional.len() > m.params.len() {
        return Err(conv_err("optional defaults exceed parameter count"));
    }
    let default_at = |i: usize| -> Result<Option<DefaultValue>, Error> {
        if m.flags & 0x08 == 0 || i < m.params.len() - m.optional.len() {
            return Ok(None);
        }
        let (value, kind) = m.optional[i - (m.params.len() - m.optional.len())];
        Ok(Some(default_from_pair(value, kind)?))
    };
    let mut params = Vec::with_capacity(m.params.len());
    for (i, &kind) in m.params.iter().enumerate() {
        let name = if m.flags & 0x80 != 0 {
            match m.param_names.get(i) {
                Some(&0) | None => None,
                Some(&n) => Some(Index::new(n)),
            }
        } else {
            None
        };
        params.push(MethodParam {
            name,
            kind: Index::new(kind),
            default_value: default_at(i)?,
        });
    }
    Ok(SwfMethod {
        name: Index::new(m.name),
        params,
        return_type: Index::new(m.return_type),
        flags: MethodFlags::from_bits_truncate(m.flags),
        body: None,
    })
}

fn method_from_swf(m: &SwfMethod) -> Result<Method, Error> {
    let mut flags = m.flags.bits();
    let mut optional: Vec<(u32, u8)> = Vec::new();
    let mut seen_default = false;
    for p in &m.params {
        match &p.default_value {
            Some(dv) => {
                seen_default = true;
                optional.push(default_to_pair(*dv));
            }
            None if seen_default => {
                return Err(conv_err("non-trailing parameter default"));
            }
            None => {}
        }
    }
    if !optional.is_empty() {
        flags |= 0x08;
    }
    let param_names: Vec<u32> = if flags & 0x80 != 0 || m.params.iter().any(|p| p.name.is_some()) {
        flags |= 0x80;
        m.params
            .iter()
            .map(|p| p.name.map_or(0, |n| n.as_u30()))
            .collect()
    } else {
        Vec::new()
    };
    Ok(Method {
        return_type: m.return_type.as_u30(),
        params: m.params.iter().map(|p| p.kind.as_u30()).collect(),
        name: m.name.as_u30(),
        flags,
        optional,
        param_names,
    })
}

fn instance_to_swf(inst: &Instance) -> Result<SwfInstance, Error> {
    Ok(SwfInstance {
        name: Index::new(inst.name),
        super_name: Index::new(inst.super_name),
        is_sealed: inst.flags & 0x01 != 0,
        is_final: inst.flags & 0x02 != 0,
        is_interface: inst.flags & 0x04 != 0,
        protected_namespace: inst.has_protected_ns.then(|| Index::new(inst.protected_ns)),
        interfaces: inst.interfaces.iter().map(|i| Index::new(*i)).collect(),
        init_method: Index::new(inst.init_method),
        traits: inst
            .traits
            .iter()
            .map(trait_to_swf)
            .collect::<Result<Vec<_>, Error>>()?,
    })
}

fn instance_from_swf(inst: &SwfInstance) -> Instance {
    let mut flags: u8 = 0;
    if inst.is_sealed {
        flags |= 0x01;
    }
    if inst.is_final {
        flags |= 0x02;
    }
    if inst.is_interface {
        flags |= 0x04;
    }
    if inst.protected_namespace.is_some() {
        flags |= 0x08;
    }
    Instance {
        name: inst.name.as_u30(),
        super_name: inst.super_name.as_u30(),
        flags,
        protected_ns: inst.protected_namespace.map_or(0, |n| n.as_u30()),
        has_protected_ns: inst.protected_namespace.is_some(),
        interfaces: inst.interfaces.iter().map(Index::as_u30).collect(),
        init_method: inst.init_method.as_u30(),
        traits: inst.traits.iter().map(trait_from_swf).collect(),
    }
}

fn bodies_to_swf(bodies: &[MethodBody]) -> Result<Vec<SwfBody>, Error> {
    bodies
        .iter()
        .map(|b| -> Result<SwfBody, Error> {
            Ok(SwfBody {
                method: Index::new(b.method),
                max_stack: b.max_stack,
                num_locals: b.max_locals,
                init_scope_depth: b.init_scope_depth,
                max_scope_depth: b.max_scope_depth,
                code: b.code.clone(),
                exceptions: b
                    .exceptions
                    .iter()
                    .map(|e| SwfException {
                        from_offset: e.from_offset,
                        to_offset: e.to_offset,
                        target_offset: e.target_offset,
                        type_name: Index::new(e.type_name),
                        variable_name: Index::new(e.variable_name),
                    })
                    .collect(),
                traits: b
                    .traits
                    .iter()
                    .map(trait_to_swf)
                    .collect::<Result<Vec<_>, Error>>()?,
            })
        })
        .collect()
}

fn metadata_to_swf(metadata: &[Metadata]) -> Result<Vec<SwfMetadata>, Error> {
    metadata
        .iter()
        .map(|md| -> Result<SwfMetadata, Error> {
            if md.keys.len() != md.values.len() {
                return Err(conv_err("metadata keys/values length mismatch"));
            }
            Ok(SwfMetadata {
                name: Index::new(md.name),
                items: md
                    .keys
                    .iter()
                    .zip(&md.values)
                    .map(|(&k, &v)| MetadataItem {
                        key: Index::new(k),
                        value: Index::new(v),
                    })
                    .collect(),
            })
        })
        .collect()
}
