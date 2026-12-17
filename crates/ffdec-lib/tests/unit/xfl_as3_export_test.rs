// SPDX-License-Identifier: LGPL-3.0-or-later
//! Whole-SWF AS3 pack emission into XFL packages
//! (FLEX-157 lane=xfl Part B): the converter wires
//! the landed `exportActionScript` AS3 branch
//! (`SWF.exportActionScript`, XFLConverter.java:6823
//! gate `useAS3 && exportScript`) into `scripts/`
//! extra files. Fixture builders mirror
//! `as3_script_exporter_test` (abc-crate ABCs).

use abc::constant_pool::{ConstantPool, Multiname};
use abc::structured::{Abc, Method, MethodBody, Script, Trait};
use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::xfl::{FlaVersion, XflExportSettings};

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

/// Strings: 0="" 1=pack 2=Foo 3=Main 4=Snd
/// 5=void 6=Object. Multinames: 0=any,
/// 1=pack::Foo 2=pack::Main 3=pack::Snd 4=void 5=Object.
#[allow(clippy::unwrap_used, reason = "test fixture construction")]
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

fn doabc_tag(abc: &Abc) -> Vec<u8> {
    let bytes = abc::structured::encode_abc(abc).unwrap_or_else(|_| panic!("fixture abc encodes"));
    tag_bytes(72, &bytes)
}

fn fixture_swf() -> Swf {
    let abc = fixture_abc(vec![Script {
        init_method: 0,
        traits: vec![method_trait(1, 1)],
    }]);
    swf_with_tags(&[file_attributes_as3(), doabc_tag(&abc)])
}

#[test]
fn converter_emits_as3_packs_into_scripts() {
    let swf = fixture_swf();
    let dir = std::env::temp_dir().join(format!("ffdec-xfl-as3-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let export = ffdec_lib::flash::xfl::export::export_package_with(
        &swf,
        &dir,
        XflExportSettings::default(),
        FlaVersion::Cs6,
        "As3Fixture",
    )
    .expect("XFL export succeeds");
    let foo = export
        .extra_files
        .iter()
        .find(|(path, _)| path == "scripts/pack/Foo.as")
        .expect("Foo pack emitted into scripts/");
    let text = String::from_utf8_lossy(&foo.1);
    assert!(text.contains("package pack"), "{text:?}");
    assert!(
        dir.join("scripts/pack/Foo.as").exists(),
        "package dir carries the pack file"
    );

    // Gate: exportScript=false suppresses AS3 pack emission.
    let no_scripts = XflExportSettings {
        export_script: false,
        ..XflExportSettings::default()
    };
    let export2 = ffdec_lib::flash::xfl::export::export_package_with(
        &swf,
        &dir,
        no_scripts,
        FlaVersion::Cs6,
        "As3Fixture",
    )
    .expect("XFL export succeeds without scripts");
    assert!(
        !export2
            .extra_files
            .iter()
            .any(|(path, _)| path.starts_with("scripts/")),
        "no scripts/ files when exportScript is off"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
