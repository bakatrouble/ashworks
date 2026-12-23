// SPDX-License-Identifier: LGPL-3.0-or-later
//!  regressions: method/function traits
//! bind to bodies by `method_info` (the second
//! trait field, `type_or_target`), never by
//! `slot_id`/`disp_id` (the first field) — Java
//! `TraitMethodGetterSetter`/`TraitFunction`
//! (`method_info` reads at
//! `ABCInputStream.java:596-597,608-609`; body
//! lookups `abc.findBody(method_info)` at
//! `TraitMethodGetterSetter.java:106,160` and
//! `TraitFunction.java:83,120`).
//!
//! The fixture encodes the runtime-valid patched
//! shape (user-confirmed valid AVM2): every
//! disp/slot id is 0 (auto-assigned), a Function
//! hook slot sits next to its renamed `_l`
//! method trait, a null-named slot trait is
//! present, and a namespace set repeats one
//! entry. Method indices 4/5 differ from the
//! shared disp id 0, whose method (index 0)
//! carries a distinctive wrong marker.

use ffdec_lib::flash::abc::types::traits::trait_convert::decl_tokens::class::{
    TraitDeclStmtInputs, TraitDeclStmtOutputs,
};
use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Class, Instance, Method, MethodBody, Trait};
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::flash::abc::types::traits::trait_convert::TRAIT_UNKNOWN;
use ffdec_lib::flash::abc::types::traits::trait_convert::hook_install::install_convert_hooks;
use ffdec_lib::flash::abc::types::traits::trait_convert::trait_get_method_infos;
use ffdec_lib::flash::search::MethodId;
use ffdec_lib::ir::lower::program_source;

/// Strings: 1=pack 2=Widget 3=Object 4=void
/// 5=Number 6=hook 7=hook_l 8=other_l
/// 9=markerA 10=markerB 11=wrong0 12=String
/// 13=Function. Multinames: 1=pack::Widget
/// 2=hook 3=hook_l 4=other_l 5=Object 6=void
/// 7=Number 8=String 9=Function (all pack ns).
#[expect(clippy::too_many_lines, reason = "single ABC fixture table")]
fn fixture_abc() -> Rc<Abc> {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"pack".to_vec(),
            b"Widget".to_vec(),
            b"Object".to_vec(),
            b"void".to_vec(),
            b"Number".to_vec(),
            b"hook".to_vec(),
            b"hook_l".to_vec(),
            b"other_l".to_vec(),
            b"markerA".to_vec(),
            b"markerB".to_vec(),
            b"wrong0".to_vec(),
            b"String".to_vec(),
            b"Function".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1)],
        // Index 1 repeats one namespace entry
        // (legal; runtimes ignore the duplicate).
        ns_sets: vec![vec![0], vec![1, 1, 1]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 1, name: 6 },
            Multiname::QName { ns: 1, name: 7 },
            Multiname::QName { ns: 1, name: 8 },
            Multiname::QName { ns: 1, name: 3 },
            Multiname::QName { ns: 1, name: 4 },
            Multiname::QName { ns: 1, name: 5 },
            Multiname::QName { ns: 1, name: 12 },
            Multiname::QName { ns: 1, name: 13 },
        ],
    };
    let plain = |return_type: u32, params: Vec<u32>| Method {
        return_type,
        params,
        name: 0,
        flags: 0,
        optional: vec![],
        param_names: vec![],
    };
    // 0: disp-id trap (String)->void, body reads
    // "wrong0"; 1: ctor; 2,3: fillers;
    // 4: hook_l (Number)->void; 5: other_l.
    let methods = vec![
        plain(6, vec![8]),
        plain(6, vec![]),
        plain(6, vec![]),
        plain(6, vec![]),
        plain(6, vec![7]),
        plain(7, vec![]),
    ];
    let body = |method: u32, code: Vec<u8>| MethodBody {
        method,
        max_stack: 2,
        max_locals: 2,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code,
        exceptions: vec![],
        traits: vec![],
    };
    let bodies = vec![
        // pushstring "wrong0"; pop; returnvoid
        body(0, vec![0x2c, 11, 0x29, 0x47]),
        body(1, vec![0x47]),
        // pushstring "markerA"; pop; returnvoid
        body(4, vec![0x2c, 9, 0x29, 0x47]),
        // pushstring "markerB"; returnvalue
        body(5, vec![0x2c, 10, 0x48]),
    ];
    let trait_of = |name: u32, kind: u8, slot_or_disp: u32, type_or_target: u32| Trait {
        name,
        kind,
        slot_or_disp,
        type_or_target,
        value: 0,
        value_kind: 0,
        metadata: None,
    };
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods,
        metadata: vec![],
        instances: vec![Instance {
            name: 1,
            super_name: 5,
            flags: 0,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: vec![],
            init_method: 1,
            traits: vec![
                // hook:Function slot, auto id.
                trait_of(2, 0, 0, 9),
                // Null-named slot trait (name 0).
                trait_of(0, 0, 0, 5),
                // hook_l: disp 0, method_info 4.
                trait_of(3, 1, 0, 4),
                // other_l: disp 0, method_info 5.
                trait_of(4, 1, 0, 5),
            ],
        }],
        classes: vec![Class {
            init_method: 1,
            traits: vec![],
        }],
        scripts: vec![],
        bodies,
    })
}

fn render_class(abc: &Rc<Abc>) -> String {
    use ffdec_lib::flash::abc::types::traits::trait_convert::decl_tokens::class::trait_decl_stmt;
    use ffdec_lib::flash::abc::types::traits::trait_convert::namespaces::GeneratedNamespaces;
    use ffdec_lib::ir::Dialect;
    use ffdec_lib::ir::names::PrintCtx;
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
    let mut convert_data = ConvertData::new();
    install_convert_hooks(&mut convert_data);
    let mut generated = GeneratedNamespaces::new();
    let stmts = trait_decl_stmt(
        &[],
        &TraitDeclStmtInputs {
            abc,
            abc_index: &index,
            trait_: &class_trait,
            swf_version: 10,
            is_static: false,
            class_index: -1,
            script_index: 0,
            inside_interface: false,
        },
        &mut TraitDeclStmtOutputs {
            convert_data: &mut convert_data,
            generated: &mut generated,
        },
    );
    let ctx = PrintCtx {
        reg_names: std::collections::HashMap::new(),
        has_abc: true,
        dialect: Dialect::As3,
        temp_declarations: std::collections::HashSet::new(),
        abc: Some(abc.clone()),
        abc_index: Some(Rc::new(index)),
        fully_qualified_names: Vec::new(),
        swf_version: 10,
    };
    program_source(&ctx, &stmts)
}

#[test]
fn auto_disp_methods_keep_own_signature_and_body() {
    let abc = fixture_abc();
    let text = render_class(&abc);
    let hook_start = text
        .find("function hook_l")
        .unwrap_or_else(|| panic!("hook_l rendered: {text:?}"));
    let other_start = text
        .find("function other_l")
        .unwrap_or_else(|| panic!("other_l rendered: {text:?}"));
    assert!(hook_start < other_start, "{text:?}");
    let hook_section = &text[hook_start..other_start];
    let other_section = &text[other_start..];
    assert!(
        hook_section.contains("(param1: Number): void"),
        "{hook_section:?}"
    );
    assert!(hook_section.contains("markerA"), "{hook_section:?}");
    assert!(!hook_section.contains("markerB"), "{hook_section:?}");
    assert!(other_section.contains("(): Number"), "{other_section:?}");
    assert!(other_section.contains("markerB"), "{other_section:?}");
    assert!(!other_section.contains("markerA"), "{other_section:?}");
    // The disp-id-0 method must never leak in.
    assert!(!text.contains("wrong0"), "{text:?}");
}

#[test]
fn method_infos_report_method_info_not_disp() {
    let abc = fixture_abc();
    let mut out: Vec<MethodId> = Vec::new();
    for trait_ in &abc.instances[0].traits {
        trait_get_method_infos(&abc, trait_, TRAIT_UNKNOWN, 0, &mut out);
    }
    let infos: Vec<i32> = out.iter().map(MethodId::method_index).collect();
    assert_eq!(infos, vec![4, 5], "{out:?}");
}

#[test]
fn auto_slot_and_duplicate_ns_set_survive_wire_round_trip() {
    let abc = fixture_abc();
    let bytes = ash_abc_core::structured::encode_abc(&abc).expect("fixture encodes");
    let decoded = ash_abc_core::structured::decode_abc(&bytes).expect("fixture decodes");
    let traits = &decoded.instances[0].traits;
    let shape: Vec<(u32, u32)> = traits
        .iter()
        .map(|t| (t.slot_or_disp, t.type_or_target))
        .collect();
    assert_eq!(shape, vec![(0, 9), (0, 5), (0, 4), (0, 5)]);
    assert_eq!(decoded.pool.ns_sets[1], vec![1, 1, 1]);
    // The decoded model renders the same binding.
    let text = render_class(&Rc::new(decoded));
    assert!(
        text.contains("function hook_l(param1: Number): void"),
        "{text:?}"
    );
    assert!(text.contains("function other_l(): Number"), "{text:?}");
    assert!(!text.contains("wrong0"), "{text:?}");
}
