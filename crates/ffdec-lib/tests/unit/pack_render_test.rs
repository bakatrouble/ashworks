// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-226 regression tests: AS3 pack rendering
//! (imports inside `package{}`, no stray `!`,
//! synthesized `[Embed(...)]` class headers).
//! Java references: ScriptPack.java:359-407,
//! Trait.java:986-998, InstanceInfo.java:173-326,
//! TraitClass.java:225-257.

use std::collections::HashSet;
use std::rc::Rc;

use abc::constant_pool::{ConstantPool, Multiname};
use abc::structured::{Abc, Class, Instance, Method, MethodBody, Script, Trait};
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::flash::abc::types::traits::trait_convert::script_packs;
use ffdec_lib::flash::exporters::script::as3_script_exporter::export_action_script3;
use ffdec_lib::flash::exporters::settings::script_export_settings::ScriptExportSettings;
use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
use ffdec_lib::flash::swf::Swf;

/// Strings: 0="" 1=pack 2=Foo 3=pack2 4=Base
/// 5=Object. Namespaces: 0=any 1=package pack
/// 2=package pack2. Multinames: 0=any
/// 1=pack::Foo 2=pack2::Base 3=pack::Object.
fn class_fixture_abc(instance_flags: u8) -> Rc<Abc> {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"pack".to_vec(),
            b"Foo".to_vec(),
            b"pack2".to_vec(),
            b"Base".to_vec(),
            b"Object".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1), (22, 3)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 2, name: 4 },
            Multiname::QName { ns: 1, name: 5 },
        ],
    };
    let plain_method = Method {
        return_type: 0,
        params: vec![],
        name: 0,
        flags: 0,
        optional: vec![],
        param_names: vec![],
    };
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![plain_method],
        metadata: vec![],
        instances: vec![Instance {
            name: 1,
            super_name: 2,
            flags: instance_flags,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: vec![],
            init_method: 0,
            traits: vec![],
        }],
        classes: vec![Class {
            init_method: 0,
            traits: vec![],
        }],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![Trait {
                name: 1,
                kind: 4,
                slot_or_disp: 0,
                type_or_target: 0,
                value: 0,
                value_kind: 0,
                metadata: None,
            }],
        }],
        bodies: vec![MethodBody {
            method: 0,
            max_stack: 2,
            max_locals: 2,
            init_scope_depth: 0,
            max_scope_depth: 0,
            code: vec![0x47],
            exceptions: vec![],
            traits: vec![],
        }],
    })
}

fn render_pack_text(abc: &Rc<Abc>, convert_data: &mut ConvertData) -> String {
    let packs = script_packs(abc, 0, None);
    assert_eq!(packs.len(), 1, "{packs:?}");
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(abc));
    let mut writer = GraphTextWriter::new();
    packs[0].to_source_pack(&mut writer, &index, convert_data, 10, true, &HashSet::new());
    writer.to_string()
}

#[test]
fn class_pack_imports_render_inside_package() {
    let abc = class_fixture_abc(0);
    let text = render_pack_text(&abc, &mut ConvertData::new());
    let package_at = text.find("package pack").expect("package line");
    let import_at = text.find("import pack2.Base;").expect("import line");
    assert!(
        import_at > package_at,
        "import must follow package (ScriptPack.java:359-407): {text:?}"
    );
    assert!(
        !text[..package_at].contains("import"),
        "no bare import before package: {text:?}"
    );
    // Dynamic class (flags 0, nullable): no stray "!".
    assert!(text.contains("dynamic class Foo"), "{text:?}");
    assert!(!text.contains("Foo!"), "{text:?}");
}

#[test]
fn class_pack_embed_line_renders_before_class_header() {
    let abc = class_fixture_abc(0x01);
    let mut convert_data = ConvertData::new();
    convert_data.embed_lines.insert(
        "pack.Foo".to_string(),
        vec![String::from(
            "[Embed(source=\"/_assets/assets.swf\", symbol=\"symbol42\")]",
        )],
    );
    let text = render_pack_text(&abc, &mut convert_data);
    let embed_at = text
        .find("[Embed(source=\"/_assets/assets.swf\", symbol=\"symbol42\")]")
        .expect("embed line");
    let class_at = text.find("class Foo").expect("class header");
    assert!(embed_at < class_at, "embed precedes header: {text:?}");
    // Sealed class (flags 1): no dynamic, no stray "!".
    assert!(!text.contains("dynamic"), "{text:?}");
    assert!(!text.contains("Foo!"), "{text:?}");
}

#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn tag_bytes(id: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if payload.len() < 63 {
        let word = u32::from(id) << 6 | u32::try_from(payload.len()).unwrap();
        out.extend_from_slice(&word.to_le_bytes()[..2]);
    } else {
        let word = u32::from(id) << 6 | 0x3F;
        out.extend_from_slice(&word.to_le_bytes()[..2]);
        out.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_le_bytes());
    }
    out.extend_from_slice(payload);
    out
}

#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn swf_with_tags(tags: &[Vec<u8>]) -> Swf {
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(b"FWS");
    data.push(10);
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    data.extend_from_slice(&6144u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    for tag in tags {
        data.extend_from_slice(tag);
    }
    data.extend_from_slice(&tag_bytes(0, &[]));
    let file_size = u32::try_from(data.len()).unwrap();
    data[4..8].copy_from_slice(&file_size.to_le_bytes());
    Swf::from_bytes(&data).unwrap()
}

fn file_attributes_as3() -> Vec<u8> {
    tag_bytes(69, &[0x08, 0, 0, 0])
}

#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn symbol_class_tag(pairs: &[(u16, &str)]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&u16::try_from(pairs.len()).unwrap().to_le_bytes());
    for (id, name) in pairs {
        payload.extend_from_slice(&id.to_le_bytes());
        payload.extend_from_slice(name.as_bytes());
        payload.push(0);
    }
    tag_bytes(76, &payload)
}

#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn export_assets_tag(pairs: &[(u16, &str)]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&u16::try_from(pairs.len()).unwrap().to_le_bytes());
    for (id, name) in pairs {
        payload.extend_from_slice(&id.to_le_bytes());
        payload.extend_from_slice(name.as_bytes());
        payload.push(0);
    }
    tag_bytes(56, &payload)
}

fn define_sprite_tag(id: u16) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&id.to_le_bytes());
    payload.extend_from_slice(&1u16.to_le_bytes());
    payload.extend_from_slice(&tag_bytes(0, &[]));
    tag_bytes(39, &payload)
}

fn define_binary_data_tag(id: u16, data: &[u8]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&id.to_le_bytes());
    payload.extend_from_slice(&0u32.to_le_bytes());
    payload.extend_from_slice(data);
    tag_bytes(87, &payload)
}

/// Strings: 0="" 1=pack 2=Foo 3=Bin 4=Object.
/// Multinames: 0=any 1=pack::Foo 2=pack::Bin
/// 3=pack::Object. Two simple scripts, one class
/// trait each (Foo dynamic, Bin sealed).
fn two_class_abc() -> Abc {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"pack".to_vec(),
            b"Foo".to_vec(),
            b"Bin".to_vec(),
            b"Object".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 1, name: 3 },
            Multiname::QName { ns: 1, name: 4 },
        ],
    };
    let class_trait = |name: u32, target: u32| Trait {
        name,
        kind: 4,
        slot_or_disp: 0,
        type_or_target: target,
        value: 0,
        value_kind: 0,
        metadata: None,
    };
    let instance = |name: u32, flags: u8| Instance {
        name,
        super_name: 3,
        flags,
        protected_ns: 0,
        has_protected_ns: false,
        interfaces: vec![],
        init_method: 0,
        traits: vec![],
    };
    Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![Method {
            return_type: 0,
            params: vec![],
            name: 0,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        }],
        metadata: vec![],
        instances: vec![instance(1, 0), instance(2, 0x01)],
        classes: vec![
            Class {
                init_method: 0,
                traits: vec![],
            },
            Class {
                init_method: 0,
                traits: vec![],
            },
        ],
        scripts: vec![
            Script {
                init_method: 0,
                traits: vec![class_trait(1, 0)],
            },
            Script {
                init_method: 0,
                traits: vec![class_trait(2, 1)],
            },
        ],
        bodies: vec![MethodBody {
            method: 0,
            max_stack: 2,
            max_locals: 2,
            init_scope_depth: 0,
            max_scope_depth: 0,
            code: vec![0x47],
            exceptions: vec![],
            traits: vec![],
        }],
    }
}

#[test]
fn whole_swf_export_synthesizes_embed_headers() {
    #[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
    let abc_bytes = abc::structured::encode_abc(&two_class_abc()).unwrap();
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        symbol_class_tag(&[(42, "pack.Foo")]),
        export_assets_tag(&[(7, "pack.Bin")]),
        define_sprite_tag(42),
        define_binary_data_tag(7, b"hello"),
        tag_bytes(72, &abc_bytes),
    ]);
    let files = export_action_script3(&swf, None, &ScriptExportSettings::default());
    let foo = files
        .iter()
        .find(|f| f.file_name == "pack/Foo.as")
        .expect("Foo pack file");
    let foo_text = String::from_utf8_lossy(&foo.data);
    let embed_at = foo_text
        .find("[Embed(source=\"/_assets/assets.swf\", symbol=\"symbol42\")]")
        .unwrap_or_else(|| panic!("sprite embed line: {foo_text:?}"));
    let class_at = foo_text.find("class Foo").expect("class header");
    assert!(embed_at < class_at, "embed precedes header: {foo_text:?}");
    assert!(!foo_text.contains("Foo!"), "{foo_text:?}");
    let package_at = foo_text.find("package").expect("package line");
    assert!(
        !foo_text[..package_at].contains("import"),
        "no bare import before package: {foo_text:?}"
    );

    let bin = files
        .iter()
        .find(|f| f.file_name == "pack/Bin.as")
        .expect("Bin pack file");
    let bin_text = String::from_utf8_lossy(&bin.data);
    assert!(
        bin_text.contains(
            "[Embed(source=\"/_assets/7_pack.Bin.bin\", mimeType=\"application/octet-stream\")]"
        ),
        "binary embed line: {bin_text:?}"
    );
    assert!(!bin_text.contains("Bin!"), "{bin_text:?}");
    assert!(!bin_text.contains("dynamic"), "{bin_text:?}");
}
