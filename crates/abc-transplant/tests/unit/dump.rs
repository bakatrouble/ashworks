// SPDX-License-Identifier: LGPL-3.0-or-later
use abc::operands::PoolDomain;
use abc_transplant::axis::{MethodIx, Remap};
use abc_transplant::codec::{decode, encode_model, remap_ops};
use abc_transplant::render_symbolic_abc;
use std::collections::HashMap;
use swf::avm2::types::{
    AbcFile, Class, ConstantPool, Index, Instance, Method, MethodBody, MethodFlags, MethodParam,
    Multiname, Namespace, Script, Trait, TraitKind,
};

fn idx_string(v: u32) -> Index<String> {
    Index::new(v)
}
fn idx_ns(v: u32) -> Index<swf::avm2::types::Namespace> {
    Index::new(v)
}
fn idx_mn(v: u32) -> Index<Multiname> {
    Index::new(v)
}
fn idx_method(v: u32) -> Index<Method> {
    Index::new(v)
}
fn idx_class(v: u32) -> Index<swf::avm2::types::Class> {
    Index::new(v)
}

fn tmethod(name: u32, m: u32) -> Trait {
    Trait {
        name: idx_mn(name),
        kind: TraitKind::Method {
            disp_id: 1,
            method: idx_method(m),
        },
        metadata: vec![],
        is_final: false,
        is_override: false,
    }
}

fn plain_method(name: Index<String>) -> Method {
    Method {
        name,
        params: vec![],
        return_type: idx_mn(0),
        flags: MethodFlags::empty(),
        body: None,
    }
}

fn fixture_methods() -> Vec<Method> {
    vec![
        plain_method(idx_string(5)),
        Method {
            name: idx_string(3),
            params: vec![MethodParam {
                name: Some(idx_string(5)),
                kind: idx_mn(1),
                default_value: None,
            }],
            return_type: idx_mn(1),
            flags: MethodFlags::empty(),
            body: None,
        },
        plain_method(idx_string(5)),
        plain_method(idx_string(5)),
        plain_method(Index::new(0)),
    ]
}

fn plain_body(m: u32) -> MethodBody {
    MethodBody {
        method: idx_method(m),
        max_stack: 1,
        num_locals: 1,
        init_scope_depth: 0,
        max_scope_depth: 1,
        code: vec![0x47],
        exceptions: vec![],
        traits: vec![],
    }
}

fn fixture_bodies() -> Vec<MethodBody> {
    // method1 body: getlex mn1, newfunction m4, jump +0, returnvoid.
    let code1 = vec![0x60, 0x01, 0x40, 0x04, 0x10, 0x00, 0x00, 0x00, 0x47];
    let exc = swf::avm2::types::Exception {
        from_offset: 0,
        to_offset: 4,
        target_offset: 8,
        type_name: idx_mn(1),
        variable_name: idx_mn(2),
    };
    vec![
        plain_body(0),
        MethodBody {
            method: idx_method(1),
            max_stack: 2,
            num_locals: 2,
            init_scope_depth: 0,
            max_scope_depth: 1,
            code: code1,
            exceptions: vec![exc],
            traits: vec![],
        },
        plain_body(2),
        plain_body(3),
        plain_body(4),
    ]
}

fn fixture_pool() -> ConstantPool {
    ConstantPool {
        ints: vec![],
        uints: vec![],
        doubles: vec![],
        strings: vec![
            b"pkg".to_vec(),
            b"Foo".to_vec(),
            b"bar".to_vec(),
            b"baz".to_vec(),
            b"init".to_vec(),
        ],
        namespaces: vec![Namespace::Package(idx_string(1))],
        namespace_sets: vec![],
        multinames: vec![
            Multiname::QName {
                namespace: idx_ns(1),
                name: idx_string(2),
            },
            Multiname::QName {
                namespace: idx_ns(1),
                name: idx_string(3),
            },
            Multiname::QName {
                namespace: idx_ns(1),
                name: idx_string(4),
            },
        ],
    }
}

fn fixture() -> AbcFile {
    AbcFile {
        major_version: 46,
        minor_version: 16,
        constant_pool: fixture_pool(),
        methods: fixture_methods(),
        metadata: vec![],
        instances: vec![Instance {
            name: idx_mn(1),
            super_name: idx_mn(0),
            is_sealed: true,
            is_final: false,
            is_interface: false,
            protected_namespace: None,
            interfaces: vec![idx_mn(2)],
            init_method: idx_method(2),
            traits: vec![],
        }],
        classes: vec![Class {
            init_method: idx_method(3),
            traits: vec![],
        }],
        scripts: vec![Script {
            init_method: idx_method(0),
            traits: vec![
                tmethod(2, 1),
                Trait {
                    name: idx_mn(1),
                    kind: TraitKind::Class {
                        slot_id: 1,
                        class: idx_class(0),
                    },
                    metadata: vec![],
                    is_final: false,
                    is_override: false,
                },
            ],
        }],
        method_bodies: fixture_bodies(),
    }
}

fn remap_method_ref(m: u32, remap: &Remap<'_>) -> u32 {
    remap.apply_method(MethodIx::from(m)).map_or(m, Into::into)
}

fn permute(abc: &AbcFile, perm: &[usize]) -> AbcFile {
    let n = abc.methods.len();
    let mut map: HashMap<u32, u32> = HashMap::new();
    for (new_idx, &old_idx) in perm.iter().enumerate() {
        let old_u = u32::try_from(old_idx).unwrap_or(u32::MAX);
        let new_u = u32::try_from(new_idx).unwrap_or(u32::MAX);
        map.insert(old_u, new_u);
    }
    assert_eq!(map.len(), n);
    let remap = Remap::permutation(&map);
    let mut out = abc.clone();
    let mut new_methods = abc.methods.clone();
    for (new_idx, &old_idx) in perm.iter().enumerate() {
        new_methods[new_idx] = abc.methods[old_idx].clone();
    }
    out.methods = new_methods;
    for s in &mut out.scripts {
        let v = remap_method_ref(s.init_method.as_u30(), &remap);
        s.init_method = idx_method(v);
        for t in &mut s.traits {
            if let TraitKind::Method { method, .. }
            | TraitKind::Getter { method, .. }
            | TraitKind::Setter { method, .. } = &mut t.kind
            {
                let v = remap_method_ref(method.as_u30(), &remap);
                *method = idx_method(v);
            }
            if let TraitKind::Function { function, .. } = &mut t.kind {
                let v = remap_method_ref(function.as_u30(), &remap);
                *function = idx_method(v);
            }
        }
    }
    for inst in &mut out.instances {
        let v = remap_method_ref(inst.init_method.as_u30(), &remap);
        inst.init_method = idx_method(v);
    }
    for cls in &mut out.classes {
        let v = remap_method_ref(cls.init_method.as_u30(), &remap);
        cls.init_method = idx_method(v);
    }
    for body in &mut out.method_bodies {
        let v = remap_method_ref(body.method.as_u30(), &remap);
        body.method = idx_method(v);
        let mut model = decode(&body.code, out.minor_version);
        let mut exc = body.exceptions.clone();
        remap_ops(&mut model, &mut exc, |_op, pool, value| {
            if pool != PoolDomain::Method {
                return None;
            }
            let next = remap_method_ref(value, &remap);
            if next == value {
                None
            } else {
                Some(next)
            }
        });
        body.code = encode_model(&model);
        body.exceptions = exc;
    }
    out
}

#[test]
fn method_permutation_keeps_dump_stable() {
    let abc = fixture();
    let perm = vec![4, 3, 2, 1, 0];
    let reordered = permute(&abc, &perm);
    assert_eq!(render_symbolic_abc(&abc), render_symbolic_abc(&reordered));
}
