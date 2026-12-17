// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-94 tests: AS3 whole-SWF script export
//! (`SWF.exportActionScript` AS3 branch +
//! `AS3ScriptExporter.exportActionScript3`):
//! pack files, duplicate-name suffixes, the
//! FFDecIncludeClasses file, single-file mode,
//! dispatch, and MXML generation.

use abc::constant_pool::{ConstantPool, Multiname};
use abc::structured::{Abc, Class, Instance, Method, MethodBody, Script, Trait};
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use ffdec_lib::flash::abc::types::traits::trait_convert::{ScriptPack, script_packs};
use ffdec_lib::flash::exporters::script::as3_script_exporter::{
    export_action_script, export_action_script3, mxml::generate_mxml,
};
use ffdec_lib::flash::exporters::settings::script_export_settings::ScriptExportSettings;
use ffdec_lib::flash::swf::Swf;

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

/// FileAttributes tag (id 69) with actionScript3
/// set (5th bit read MSB-first = 0x08).
fn file_attributes_as3() -> Vec<u8> {
    tag_bytes(69, &[0x08, 0, 0, 0])
}

/// Strings: 0="" 1=pack 2=Foo 3=Main 4=Snd
/// 5=void 6=Object. Namespaces: 0=any,
/// 1=package pack. Multinames: 0=any,
/// 1=pack::Foo 2=pack::Main 3=pack::Snd
/// 4=void 5=Object.
#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn fixture_abc(scripts: Vec<Script>) -> Abc {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"pack".to_vec(),
            b"Foo".to_vec(),
            b"Main".to_vec(),
            b"Snd".to_vec(),
            b"void".to_vec(),
            b"Object".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 1, name: 3 },
            Multiname::QName { ns: 1, name: 4 },
            Multiname::QName { ns: 1, name: 5 },
            Multiname::QName { ns: 1, name: 6 },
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
        body(0, vec![0x47]),
        body(1, vec![0x24, 5, 0x47]),
        body(2, vec![0x47]),
    ];
    Abc {
        minor: 16,
        major: 46,
        pool,
        methods,
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts,
        bodies,
    }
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

fn script_with(traits: Vec<Trait>) -> Script {
    Script {
        init_method: 0,
        traits,
    }
}

#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn doabc_tag(abc: &Abc) -> Vec<u8> {
    let bytes = abc::structured::encode_abc(abc).unwrap();
    tag_bytes(72, &bytes)
}

#[test]
fn threads_setting_does_not_change_output() {
    let abc = fixture_abc(vec![script_with(vec![
        method_trait(1, 1),
        method_trait(2, 2),
    ])]);
    let swf = swf_with_tags(&[file_attributes_as3(), doabc_tag(&abc)]);
    let sequential = export_action_script(
        &swf,
        None,
        &ScriptExportSettings {
            threads: 1,
            ..ScriptExportSettings::default()
        },
    );
    let parallel = export_action_script(
        &swf,
        None,
        &ScriptExportSettings {
            threads: 4,
            ..ScriptExportSettings::default()
        },
    );
    assert_eq!(
        sequential, parallel,
        "threads=1 and threads=4 exports must be byte-identical"
    );
    assert!(!sequential.is_empty(), "packs exported");
}

#[test]
fn whole_swf_export_writes_pack_files() {
    let abc = fixture_abc(vec![script_with(vec![
        method_trait(1, 1),
        method_trait(2, 2),
    ])]);
    let swf = swf_with_tags(&[file_attributes_as3(), doabc_tag(&abc)]);
    assert!(swf.is_as3());
    let files = export_action_script(&swf, None, &ScriptExportSettings::default());
    let names: Vec<&str> = files.iter().map(|f| f.file_name.as_str()).collect();
    assert!(
        names.contains(&"pack/Foo.as"),
        "Foo pack file missing: {names:?}"
    );
    assert!(
        names.contains(&"pack/Main.as"),
        "Main pack file missing: {names:?}"
    );
    assert!(
        names.contains(&"script_0.as"),
        "tail pack file missing: {names:?}"
    );
    let foo = files
        .iter()
        .find(|f| f.file_name == "pack/Foo.as")
        .expect("Foo file");
    let text = String::from_utf8_lossy(&foo.data);
    assert!(text.contains("package pack"), "{text:?}");
    assert!(text.contains("function Foo"), "{text:?}");
}

#[test]
fn duplicate_export_names_get_numeric_suffix() {
    let abc = fixture_abc(vec![
        script_with(vec![method_trait(1, 1)]),
        script_with(vec![method_trait(1, 1)]),
    ]);
    let swf = swf_with_tags(&[file_attributes_as3(), doabc_tag(&abc)]);
    let files = export_action_script3(&swf, None, &ScriptExportSettings::default());
    let names: Vec<&str> = files.iter().map(|f| f.file_name.as_str()).collect();
    assert!(names.contains(&"pack/Foo.as"), "{names:?}");
    assert!(names.contains(&"pack/Foo_2.as"), "{names:?}");
}

#[test]
fn single_file_export_joins_packs() {
    let abc = fixture_abc(vec![script_with(vec![
        method_trait(1, 1),
        method_trait(2, 2),
    ])]);
    let swf = swf_with_tags(&[file_attributes_as3(), doabc_tag(&abc)]);
    let settings = ScriptExportSettings {
        single_file: true,
        ..ScriptExportSettings::default()
    };
    let files = export_action_script3(&swf, None, &settings);
    assert_eq!(files.len(), 1, "{files:?}");
    assert_eq!(files[0].file_name, "");
    let text = String::from_utf8_lossy(&files[0].data);
    assert!(text.contains("function Foo"), "{text:?}");
    assert!(text.contains("function Main"), "{text:?}");
}

#[test]
fn non_as3_swf_exports_nothing() {
    let swf = swf_with_tags(&[]);
    assert!(!swf.is_as3());
    let files = export_action_script(&swf, None, &ScriptExportSettings::default());
    assert!(files.is_empty(), "{files:?}");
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
    assert!(payload.len() < 63, "fixture payload must fit short header");
    tag_bytes(76, &payload)
}

#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn define_sound_tag(id: u16) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&id.to_le_bytes());
    // MP3 format (2), 44kHz code (3), 16-bit, stereo.
    payload.push(0x3B);
    payload.extend_from_slice(&0u32.to_le_bytes());
    tag_bytes(14, &payload)
}

#[test]
fn include_classes_file_for_sound_class() {
    let abc = fixture_abc(vec![script_with(vec![
        method_trait(2, 2),
        method_trait(3, 1),
    ])]);
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        symbol_class_tag(&[(0, "pack.Main"), (5, "pack.Snd")]),
        define_sound_tag(5),
        doabc_tag(&abc),
    ]);
    let files = export_action_script3(&swf, None, &ScriptExportSettings::default());
    let include = files
        .iter()
        .find(|f| f.file_name == "pack/FFDecIncludeClasses.as")
        .expect("include classes file");
    let text = String::from_utf8_lossy(&include.data);
    assert!(
        text.contains("public class FFDecIncludeClasses"),
        "{text:?}"
    );
    assert!(text.contains("import pack.Snd;"), "{text:?}");
    assert!(text.contains("pack.Snd;"), "{text:?}");
    let main = files
        .iter()
        .find(|f| f.file_name == "pack/Main.as")
        .expect("Main file");
    let main_text = String::from_utf8_lossy(&main.data);
    assert!(
        main_text.contains("__ffdec_include_classes"),
        "{main_text:?}"
    );
}

/// Strings: 0="" 1=pack 2=Main 3=spark.components
/// 4=Application 5=title 6=hello. Namespaces:
/// 0=any 1=package pack 2=package spark.components.
/// Multinames: 0=any 1=pack::Main
/// 2=spark.components::Application 3=title.
fn mxml_abc() -> std::rc::Rc<Abc> {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"pack".to_vec(),
            b"Main".to_vec(),
            b"spark.components".to_vec(),
            b"Application".to_vec(),
            b"title".to_vec(),
            b"hello".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1), (22, 3)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 2, name: 4 },
            Multiname::QName { ns: 0, name: 5 },
        ],
    };
    let method = |name: u32, ret: u32| Method {
        return_type: ret,
        params: vec![],
        name,
        flags: 0,
        optional: vec![],
        param_names: vec![],
    };
    // iinit: getlocal0; pushstring 6 ("hello");
    // initproperty 3 (title); returnvoid.
    let body = |method: u32, code: Vec<u8>| MethodBody {
        method,
        max_stack: 2,
        max_locals: 1,
        init_scope_depth: 1,
        max_scope_depth: 1,
        code,
        exceptions: vec![],
        traits: vec![],
    };
    let iinit_body = body(1, vec![0xD0, 0x2C, 6, 0x68, 3, 0x47]);
    let sinit_body = body(0, vec![0x47]);
    std::rc::Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![method(0, 0), method(2, 0)],
        metadata: vec![],
        instances: vec![Instance {
            name: 1,
            super_name: 2,
            flags: 0,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: vec![],
            init_method: 1,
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
        bodies: vec![sinit_body, iinit_body],
    })
}

#[test]
fn mxml_generation_for_spark_superclass() {
    let abc = mxml_abc();
    let packs: Vec<ScriptPack> = script_packs(&abc, 0, None);
    assert_eq!(packs.len(), 1, "{packs:?}");
    let index = AbcIndexing::new();
    let mxml = generate_mxml(10, &index, &packs[0]);
    assert!(
        mxml.starts_with("<?xml version=\"1.0\" encoding=\"utf-8\"?>"),
        "{mxml:?}"
    );
    assert!(mxml.contains("<s:Application"), "{mxml:?}");
    assert!(
        mxml.contains("xmlns:s=\"library://ns.adobe.com/flex/spark\""),
        "{mxml:?}"
    );
    assert!(
        mxml.contains("xmlns:fx=\"http://ns.adobe.com/mxml/2009\""),
        "{mxml:?}"
    );
}
