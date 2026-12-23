//! Legacy `structured` view <-> unified [`crate::model`] conversion.
//!
//! The `structured` types keep their historical `u32` index fields
//! for the `ffdec-lib` consumer (a concurrent consumer); all
//! decoding/encoding goes through the one unified model reader.

use super::{Abc, Class, Exception, Instance, Metadata, Method, MethodBody, Script, Trait};
use crate::model::{self, ValueRef};

/// Unified typed model -> legacy structured view.
#[must_use]
pub fn to_legacy(m: model::Abc) -> Abc {
    Abc {
        minor: m.minor,
        major: m.major,
        pool: m.pool,
        methods: m.methods.into_iter().map(from_method).collect(),
        metadata: m.metadata.into_iter().map(from_metadata).collect(),
        instances: m.instances.into_iter().map(from_instance).collect(),
        classes: m
            .classes
            .into_iter()
            .map(|c| Class {
                init_method: c.init_method.raw(),
                traits: c.traits.into_iter().map(from_trait).collect(),
            })
            .collect(),
        scripts: m
            .scripts
            .into_iter()
            .map(|s| Script {
                init_method: s.init_method.raw(),
                traits: s.traits.into_iter().map(from_trait).collect(),
            })
            .collect(),
        bodies: m.bodies.into_iter().map(from_model_method).collect(),
    }
}

/// Legacy structured view -> unified typed model.
#[must_use]
pub fn from_legacy(a: Abc) -> model::Abc {
    model::Abc {
        minor: a.minor,
        major: a.major,
        pool: a.pool,
        methods: a.methods.into_iter().map(to_method).collect(),
        metadata: a.metadata.into_iter().map(to_metadata).collect(),
        instances: a.instances.into_iter().map(to_instance).collect(),
        classes: a
            .classes
            .into_iter()
            .map(|c| model::Class {
                init_method: model::MethodIdx(c.init_method),
                traits: c.traits.into_iter().map(to_trait).collect(),
            })
            .collect(),
        scripts: a
            .scripts
            .into_iter()
            .map(|s| model::Script {
                init_method: model::MethodIdx(s.init_method),
                traits: s.traits.into_iter().map(to_trait).collect(),
            })
            .collect(),
        bodies: a.bodies.into_iter().map(to_model_method).collect(),
    }
}

fn from_method(m: model::Method) -> Method {
    Method {
        return_type: m.return_type.raw(),
        params: m.params.into_iter().map(model::MultinameIdx::raw).collect(),
        name: m.name.raw(),
        flags: m.flags,
        optional: m.optional.into_iter().map(|v| (v.index, v.kind)).collect(),
        param_names: m
            .param_names
            .into_iter()
            .map(model::StringIdx::raw)
            .collect(),
    }
}

fn to_method(m: Method) -> model::Method {
    model::Method {
        return_type: model::MultinameIdx(m.return_type),
        params: m.params.into_iter().map(model::MultinameIdx).collect(),
        name: model::StringIdx(m.name),
        flags: m.flags,
        optional: m
            .optional
            .into_iter()
            .map(|(index, kind)| ValueRef::new(index, kind))
            .collect(),
        param_names: m.param_names.into_iter().map(model::StringIdx).collect(),
    }
}

fn from_metadata(m: model::Metadata) -> Metadata {
    Metadata {
        name: m.name.raw(),
        keys: m.keys.into_iter().map(model::StringIdx::raw).collect(),
        values: m.values.into_iter().map(model::StringIdx::raw).collect(),
    }
}

fn to_metadata(m: Metadata) -> model::Metadata {
    model::Metadata {
        name: model::StringIdx(m.name),
        keys: m.keys.into_iter().map(model::StringIdx).collect(),
        values: m.values.into_iter().map(model::StringIdx).collect(),
    }
}

fn from_trait(t: model::Trait) -> Trait {
    Trait {
        name: t.name.raw(),
        kind: t.kind,
        slot_or_disp: t.slot_or_disp,
        type_or_target: t.target,
        value: t.value.index,
        value_kind: t.value.kind,
        metadata: t
            .metadata
            .map(|list| list.into_iter().map(model::MetadataIdx::raw).collect()),
    }
}

fn to_trait(t: Trait) -> model::Trait {
    model::Trait {
        name: model::MultinameIdx(t.name),
        kind: t.kind,
        slot_or_disp: t.slot_or_disp,
        target: t.type_or_target,
        value: ValueRef::new(t.value, t.value_kind),
        metadata: t
            .metadata
            .map(|list| list.into_iter().map(model::MetadataIdx).collect()),
    }
}

fn from_instance(i: model::Instance) -> Instance {
    Instance {
        name: i.name.raw(),
        super_name: i.super_name.raw(),
        flags: i.flags,
        protected_ns: i.protected_ns.raw(),
        has_protected_ns: i.has_protected_ns,
        interfaces: i
            .interfaces
            .into_iter()
            .map(model::MultinameIdx::raw)
            .collect(),
        init_method: i.init_method.raw(),
        traits: i.traits.into_iter().map(from_trait).collect(),
    }
}

fn to_instance(i: Instance) -> model::Instance {
    model::Instance {
        name: model::MultinameIdx(i.name),
        super_name: model::MultinameIdx(i.super_name),
        flags: i.flags,
        protected_ns: model::NsIdx(i.protected_ns),
        has_protected_ns: i.has_protected_ns,
        interfaces: i.interfaces.into_iter().map(model::MultinameIdx).collect(),
        init_method: model::MethodIdx(i.init_method),
        traits: i.traits.into_iter().map(to_trait).collect(),
    }
}

fn from_model_method(b: model::MethodBody) -> MethodBody {
    MethodBody {
        method: b.method.raw(),
        max_stack: b.max_stack,
        max_locals: b.max_locals,
        init_scope_depth: b.init_scope_depth,
        max_scope_depth: b.max_scope_depth,
        code: b.code,
        exceptions: b
            .exceptions
            .into_iter()
            .map(|e| Exception {
                from_offset: e.from_offset,
                to_offset: e.to_offset,
                target_offset: e.target_offset,
                type_name: e.type_name.raw(),
                variable_name: e.variable_name.raw(),
            })
            .collect(),
        traits: b.traits.into_iter().map(from_trait).collect(),
    }
}

fn to_model_method(b: MethodBody) -> model::MethodBody {
    model::MethodBody {
        method: model::MethodIdx(b.method),
        max_locals: b.max_locals,
        init_scope_depth: b.init_scope_depth,
        max_scope_depth: b.max_scope_depth,
        max_stack: b.max_stack,
        code: b.code,
        exceptions: b
            .exceptions
            .into_iter()
            .map(|e| model::Exception {
                from_offset: e.from_offset,
                to_offset: e.to_offset,
                target_offset: e.target_offset,
                type_name: model::MultinameIdx(e.type_name),
                variable_name: model::MultinameIdx(e.variable_name),
            })
            .collect(),
        traits: b.traits.into_iter().map(to_trait).collect(),
    }
}
