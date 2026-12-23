// SPDX-License-Identifier: LGPL-3.0-or-later
//! ScriptInfo.getPacks
//! grouping + ScriptPack source core.

use ffdec_lib::flash::abc::types::traits::trait_convert::decl_tokens::class::{
    TraitDeclStmtInputs, TraitDeclStmtOutputs,
};
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Method, MethodBody, Script, Trait};
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::flash::abc::types::traits::trait_convert::hook_install::install_convert_hooks;
use ffdec_lib::flash::abc::types::traits::trait_convert::namespaces::GeneratedNamespaces;
use ffdec_lib::flash::abc::types::traits::trait_convert::script_pack::ScriptPackSourceExt;
use ffdec_lib::flash::abc::types::traits::trait_convert::{ScriptPack, script_packs};
use ffdec_lib::ir::lower::program_source;

/// Fresh convert data with flash trait hooks installed.
fn hooked_convert_data() -> ConvertData {
    let mut convert_data = ConvertData::new();
    install_convert_hooks(&mut convert_data);
    convert_data
}

/// Strings: 0="" 1=pack 2=Foo 3=helper 4=go
/// 5=void 6=Object 7=Bar. Namespaces: 0=any
/// 1=package pack 2=private. Multinames:
/// 0=any 1=pack::Foo 2=private::helper
/// 3=pack::go 4=void 5=Object 6=pack::Bar.
fn fixture_abc(script_traits: Vec<Trait>, sinit_code: Vec<u8>) -> Rc<Abc> {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"pack".to_vec(),
            b"Foo".to_vec(),
            b"helper".to_vec(),
            b"go".to_vec(),
            b"void".to_vec(),
            b"Object".to_vec(),
            b"Bar".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1), (5, 1)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 2, name: 3 },
            Multiname::QName { ns: 1, name: 4 },
            Multiname::QName { ns: 1, name: 5 },
            Multiname::QName { ns: 1, name: 6 },
            Multiname::QName { ns: 1, name: 7 },
        ],
    };
    let plain_method = |name: u32| Method {
        return_type: 4,
        params: vec![],
        name,
        flags: 0,
        optional: vec![],
        param_names: vec![],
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
        plain_method(2),
        plain_method(3),
        plain_method(6),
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
        body(0, sinit_code),
        body(1, vec![0x24, 5, 0x47]),
        body(2, vec![0x24, 5, 0x47]),
        body(3, vec![0x47]),
    ];
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods,
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![Script {
            init_method: 0,
            traits: script_traits,
        }],
        bodies,
    })
}

fn method_trait(name: u32, method: u32) -> Trait {
    Trait {
        name,
        kind: 1,
        slot_or_disp: 0,
        type_or_target: method,
        value: 0,
        value_kind: 0,
        metadata: None,
    }
}

#[test]
fn simple_pack_groups_leading_private_trait() {
    let abc = fixture_abc(vec![method_trait(2, 1), method_trait(3, 2)], vec![0x47]);
    let packs = script_packs(&abc, 0, None);
    assert_eq!(packs.len(), 1, "{packs:?}");
    let pack = &packs[0];
    assert!(pack.is_simple, "{pack:?}");
    assert_eq!(pack.trait_indices, vec![1, 0], "{pack:?}");
    assert_eq!(pack.package_name, "pack", "{pack:?}");
    assert_eq!(pack.script_name, "go", "{pack:?}");

    let index = AbcIndexing::new();
    let text = pack.to_source_pack_source(
        &index,
        &mut hooked_convert_data(),
        10,
        true,
        &HashSet::new(),
        &mut GeneratedNamespaces::new(),
    );
    assert!(text.contains("package pack"), "{text:?}");
    assert!(text.contains("function go"), "{text:?}");
    assert!(text.contains("function helper"), "{text:?}");
}

#[test]
fn non_simple_script_pack_emits_include_lines() {
    let abc = fixture_abc(vec![method_trait(3, 2), method_trait(6, 3)], vec![0x47]);
    let packs = script_packs(&abc, 0, None);
    assert_eq!(packs.len(), 3, "{packs:?}");
    let tail = &packs[2];
    assert!(!tail.is_simple, "{tail:?}");
    assert!(tail.trait_indices.is_empty(), "{tail:?}");
    assert_eq!(tail.script_name, "script_0", "{tail:?}");

    let index = AbcIndexing::new();
    let text = tail.to_source_pack_source(
        &index,
        &mut hooked_convert_data(),
        10,
        true,
        &HashSet::new(),
        &mut GeneratedNamespaces::new(),
    );
    assert!(text.contains("include \"pack/go.as\";"), "{text:?}");
    assert!(text.contains("include \"pack/Bar.as\";"), "{text:?}");
}

#[test]
fn convert_pack_detects_empty_script_initializer() {
    let index = AbcIndexing::new();
    let empty_abc = fixture_abc(vec![method_trait(3, 2)], vec![0x47]);
    let pack: &ScriptPack = &script_packs(&empty_abc, 0, None)[0];
    assert!(
        pack.convert_pack(&index, &mut hooked_convert_data(), 10, &HashSet::new()),
        "returnvoid-only sinit must be empty"
    );

    let busy_abc = fixture_abc(vec![method_trait(3, 2)], vec![0x24, 5, 0x29, 0x47]);
    let pack: &ScriptPack = &script_packs(&busy_abc, 0, None)[0];
    assert!(
        !pack.convert_pack(&index, &mut hooked_convert_data(), 10, &HashSet::new()),
        "pushstring/pop sinit must not be empty"
    );
}

#[test]
fn convert_pack_prepasses_traits_before_printing() {
    //: convert_pack runs the Java
    // NulWriter pre-pass over pack traits (here a
    // package-kind method trait) into the shared
    // ConvertData; printing afterwards still emits the
    // trait exactly once and a second pre-pass does not
    // duplicate assigned values or panic.
    let abc = fixture_abc(vec![method_trait(3, 2)], vec![0x47]);
    let pack: &ScriptPack = &script_packs(&abc, 0, None)[0];
    let index = AbcIndexing::new();
    let mut convert_data = ConvertData::new();
    install_convert_hooks(&mut convert_data);
    assert!(
        pack.convert_pack(&index, &mut convert_data, 10, &HashSet::new()),
        "returnvoid-only sinit must be empty"
    );
    let assigned_after_first = convert_data.assigned_values.len();
    assert!(
        pack.convert_pack(&index, &mut convert_data, 10, &HashSet::new()),
        "second pre-pass keeps sinit emptiness"
    );
    assert_eq!(
        convert_data.assigned_values.len(),
        assigned_after_first,
        "pre-pass is idempotent for assigned values"
    );
    let text = pack.to_source_pack_source(
        &index,
        &mut convert_data,
        10,
        true,
        &HashSet::new(),
        &mut GeneratedNamespaces::new(),
    );
    assert_eq!(text.matches("function go").count(), 1, "{text:?}");
}

#[test]
fn class_trait_emits_swf_metadata_line() {
    // The synthesized [SWF(...)]
    // document-class line (ConvertData.swf_metadata_lines,
    // Java TraitClass.java:220) prints before the class
    // header when the raw class name matches.
    use ffdec_lib::flash::abc::types::traits::trait_convert::decl_tokens::class::trait_decl_stmt;
    use ffdec_lib::flash::abc::types::traits::trait_convert::namespaces::GeneratedNamespaces;
    use ffdec_lib::ir::Dialect;
    use ffdec_lib::ir::names::PrintCtx;

    let abc_rc = crate::avm2_property_fixture::make_abc();
    let abc_rc = Rc::new(abc_rc);
    let index = AbcIndexing::new();
    let trait_ = Trait {
        name: 3,
        kind: 4,
        slot_or_disp: 0,
        type_or_target: 0,
        value: 0,
        value_kind: 0,
        metadata: None,
    };
    let mut convert_data = ConvertData::new();
    install_convert_hooks(&mut convert_data);
    convert_data.swf_metadata_lines.insert(
        "com.example.Foo".to_string(),
        "[SWF(width=\"550\",height=\"400\",backgroundColor=\"#FFFFFF\",frameRate=\"24\")]"
            .to_string(),
    );
    let mut generated = GeneratedNamespaces::new();
    let stmts = trait_decl_stmt(
        &[],
        &TraitDeclStmtInputs {
            abc: &abc_rc,
            abc_index: &index,
            trait_: &trait_,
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
        temp_declarations: HashSet::new(),
        abc: Some(abc_rc.clone()),
        abc_index: Some(Rc::new(index.clone())),
        fully_qualified_names: Vec::new(),
        swf_version: 10,
    };
    let text = program_source(&ctx, &stmts);
    let swf_pos = text.find("[SWF(").expect("[SWF] line emitted");
    let class_pos = text.find("class Foo").expect("class header emitted");
    assert!(swf_pos < class_pos, "{text:?}");
    assert!(text.contains("frameRate=\"24\""), "{text:?}");
}
