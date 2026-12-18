// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS3 frame-script recovery tests (FLEX-157
//! lane=xfl script seam S3): `addFrameScript`
//! registrations in a document-class constructor
//! recover per-frame script text (Java
//! `getFrameScriptsFromPack`,
//! XFLConverter.java:4077-4202). The ABC fixture
//! is built programmatically (the
//! `method_body_to_source_test` pattern); the
//! scene merge path is covered by
//! `xfl_script_test`.

// ---- S3: AS3 frame-script recovery ----

fn as3_fixture_abc() -> std::rc::Rc<abc::structured::Abc> {
    use abc::constant_pool::{ConstantPool, Multiname};
    use abc::structured::{Abc, Class, Instance, Method, MethodBody, Script, Trait};

    // Pool indices: strings 0="",1="Doc",2="frame1",3="addFrameScript",
    // 4="trace",5="hello frame",6="frame2"; namespaces 0=dummy,
    // 1=package(0x16), 2=public(0x08); multinames 1=Doc(pkg),
    // 2=frame1,3=addFrameScript,4=trace,5=frame2.
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"Doc".to_vec(),
            b"frame1".to_vec(),
            b"addFrameScript".to_vec(),
            b"trace".to_vec(),
            b"hello frame".to_vec(),
            b"frame2".to_vec(),
        ],
        namespaces: vec![(0, 0), (0x16, 0), (0x08, 0)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 1 },
            Multiname::QName { ns: 2, name: 2 },
            Multiname::QName { ns: 2, name: 3 },
            Multiname::QName { ns: 2, name: 4 },
            Multiname::QName { ns: 2, name: 6 },
        ],
    };
    let bare_trait = |name: u32, kind: u8, slot_or_disp: u32, type_or_target: u32| Trait {
        name,
        kind,
        slot_or_disp,
        type_or_target,
        value: 0,
        value_kind: 0,
        metadata: None,
    };
    let method = || Method {
        return_type: 0,
        params: vec![],
        name: 0,
        flags: 0,
        optional: vec![],
        param_names: vec![],
    };
    // iinit: this.addFrameScript(0, this.frame1);
    // this.addFrameScript(1, this.frame2); returnvoid
    let ctor_code = vec![
        0xD0, 0x00, 0x24, 0x00, 0xD0, 0x00, 0x66, 0x02, 0x4F, 0x03, 0x02, 0xD0, 0x00, 0x24, 0x01,
        0xD0, 0x00, 0x66, 0x05, 0x4F, 0x03, 0x02, 0x47,
    ];
    // frame1: trace("hello frame"); returnvoid
    let frame_code = vec![0x60, 0x04, 0x2C, 0x05, 0x4F, 0x04, 0x01, 0x47];
    let body = |method: u32, code: Vec<u8>| MethodBody {
        method,
        max_stack: 3,
        max_locals: 1,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code,
        exceptions: vec![],
        traits: vec![],
    };
    std::rc::Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![method(), method(), method()],
        metadata: vec![],
        instances: vec![Instance {
            name: 1,
            super_name: 0,
            flags: 0,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: vec![],
            init_method: 0,
            traits: vec![bare_trait(2, 1, 0, 1), bare_trait(5, 1, 0, 2)],
        }],
        classes: vec![Class {
            init_method: 0,
            traits: vec![],
        }],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![bare_trait(1, 4, 0, 0)],
        }],
        bodies: vec![
            body(0, ctor_code),
            body(1, frame_code.clone()),
            body(2, frame_code),
        ],
    })
}

#[test]
fn as3_add_frame_script_recovers_frame_script_text() {
    use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
    use ffdec_lib::flash::xfl::converter::script_as3::frame_scripts_from_pack;

    let abc = as3_fixture_abc();
    let indexing = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));
    let scripts = frame_scripts_from_pack(&indexing, 10, "Doc", 1, false, None);
    let script = scripts
        .get(&0)
        .unwrap_or_else(|| panic!("frame 0 script recovered: {scripts:?}"));
    assert!(script.contains("trace"), "trace call rendered: {script}");
    assert!(
        script.contains("\"hello frame\""),
        "string rendered: {script}"
    );

    // Unknown class names recover nothing.
    let none = frame_scripts_from_pack(&indexing, 10, "Missing", 1, false, None);
    assert!(none.is_empty(), "no pack, no scripts: {none:?}");

    // Parallel path (two frame bodies): identical
    // output to the sequential reference.
    let parallel = frame_scripts_from_pack(&indexing, 10, "Doc", 4, false, None);
    assert_eq!(parallel, scripts, "threads=4 frame scripts must match");
    assert!(parallel.contains_key(&1), "frame 1 recovered: {parallel:?}");
}
