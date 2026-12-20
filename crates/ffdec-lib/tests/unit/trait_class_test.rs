// SPDX-License-Identifier: LGPL-3.0-or-later
//! TraitClass AS conversion
//! (class header, instance/static traits,
//! constructor, interface form).

use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Class, Instance, Method, MethodBody, Trait};
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::flash::abc::types::traits::trait_convert::{
    class_trait_to_string, write_class_header,
};

/// Strings: 1=pack 2=Foo 3=bar 4=Object 5=void
/// 6=p1 7=clsVar. Multinames: 1=pack::Foo 2=bar
/// 3=Object 4=void 5=clsVar.
fn fixture_abc(instance_flags: u8) -> Rc<Abc> {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"pack".to_vec(),
            b"Foo".to_vec(),
            b"bar".to_vec(),
            b"Object".to_vec(),
            b"void".to_vec(),
            b"p1".to_vec(),
            b"clsVar".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 1, name: 3 },
            Multiname::QName { ns: 1, name: 4 },
            Multiname::QName { ns: 1, name: 5 },
            Multiname::QName { ns: 1, name: 7 },
        ],
    };
    let methods = vec![
        Method {
            return_type: 0,
            params: vec![],
            name: 0,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        },
        Method {
            return_type: 4,
            params: vec![3],
            name: 2,
            flags: 0x80,
            optional: vec![],
            param_names: vec![6],
        },
    ];
    let instances = vec![Instance {
        name: 1,
        super_name: 3,
        flags: instance_flags,
        protected_ns: 0,
        has_protected_ns: false,
        interfaces: vec![],
        init_method: 0,
        traits: vec![Trait {
            name: 5,
            kind: 0,
            slot_or_disp: 1,
            type_or_target: 3,
            value: 0,
            value_kind: 0,
            metadata: None,
        }],
    }];
    let classes = vec![Class {
        init_method: 0,
        traits: vec![Trait {
            name: 2,
            kind: 1,
            slot_or_disp: 0,
            type_or_target: 1,
            value: 0,
            value_kind: 0,
            metadata: None,
        }],
    }];
    let bodies = vec![MethodBody {
        method: 1,
        max_stack: 2,
        max_locals: 2,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: vec![0x24, 5, 0x47],
        exceptions: vec![],
        traits: vec![],
    }];
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods,
        metadata: vec![],
        instances,
        classes,
        scripts: vec![],
        bodies,
    })
}

#[test]
fn class_header_and_body() {
    let abc = fixture_abc(0);
    let pool = Avm2ConstantPool::new(abc.clone());
    let mut tokens = genco_lang_as3::Tokens::new();
    write_class_header(&mut tokens, &abc, &pool, &abc.instances[0], &[], &[]);
    let header = ffdec_lib::ir::tokens::tokens_to_string(&tokens);
    // Flags 0 = nullable (CLASS_NON_NULLABLE clear):
    // no "!" marker (Java InstanceInfo.java:324-326).
    assert!(header.contains("class Foo"), "{header:?}");
    assert!(!header.contains("Foo!"), "{header:?}");
    assert!(!header.contains("extends"), "{header:?}");
    assert!(header.contains("dynamic"), "{header:?}");

    let index = AbcIndexing::new();
    let class_trait = Trait {
        name: 1,
        kind: 4,
        slot_or_disp: 0,
        type_or_target: 0,
        value: 0,
        value_kind: 0,
        metadata: None,
    };
    let mut tokens = genco_lang_as3::Tokens::new();
    class_trait_to_string(
        &mut tokens,
        &abc,
        &index,
        &class_trait,
        &mut ConvertData::new(),
        10,
        0,
        &[],
    );
    let text = ffdec_lib::ir::tokens::tokens_to_string(&tokens);
    assert!(text.contains("var clsVar:Object;"), "{text:?}");
    assert!(text.contains("function Foo("), "{text:?}");
    assert!(text.contains("function bar(p1:Object) : void"), "{text:?}");
}

#[test]
fn interface_class_no_ctor_no_bang() {
    let abc = fixture_abc(0x04);
    let index = AbcIndexing::new();
    let class_trait = Trait {
        name: 1,
        kind: 4,
        slot_or_disp: 0,
        type_or_target: 0,
        value: 0,
        value_kind: 0,
        metadata: None,
    };
    let mut tokens = genco_lang_as3::Tokens::new();
    class_trait_to_string(
        &mut tokens,
        &abc,
        &index,
        &class_trait,
        &mut ConvertData::new(),
        10,
        0,
        &[],
    );
    let text = ffdec_lib::ir::tokens::tokens_to_string(&tokens);
    assert!(text.contains("interface Foo"), "{text:?}");
    assert!(!text.contains("Foo!"), "{text:?}");
    assert!(!text.contains("function Foo("), "{text:?}");
    assert!(text.contains("function bar(p1:Object) : void;"), "{text:?}");
}

#[test]
fn non_nullable_class_header_has_bang() {
    // CLASS_NON_NULLABLE (0x10) set: Java prints the
    // marker (InstanceInfo.java:324-326, :396-398).
    let abc = fixture_abc(0x10);
    let pool = Avm2ConstantPool::new(abc.clone());
    let mut tokens = genco_lang_as3::Tokens::new();
    write_class_header(&mut tokens, &abc, &pool, &abc.instances[0], &[], &[]);
    let header = ffdec_lib::ir::tokens::tokens_to_string(&tokens);
    assert!(header.contains("class Foo!"), "{header:?}");
    assert!(header.contains("dynamic"), "{header:?}");
}

#[test]
fn sealed_class_header_has_no_bang() {
    // CLASS_SEALED (0x01) without NON_NULLABLE:
    // plain sealed class, no marker, no dynamic.
    let abc = fixture_abc(0x01);
    let pool = Avm2ConstantPool::new(abc.clone());
    let mut tokens = genco_lang_as3::Tokens::new();
    write_class_header(&mut tokens, &abc, &pool, &abc.instances[0], &[], &[]);
    let header = ffdec_lib::ir::tokens::tokens_to_string(&tokens);
    assert!(header.contains("class Foo"), "{header:?}");
    assert!(!header.contains("Foo!"), "{header:?}");
    assert!(!header.contains("dynamic"), "{header:?}");
}
