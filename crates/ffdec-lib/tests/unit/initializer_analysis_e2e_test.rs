// SPDX-License-Identifier: LGPL-3.0-or-later
//! End-to-end tests: AS3 initializer
//! analysis (`flash/xfl/initializer_analysis`)
//! over a bytecode-built SWF fixture.

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Exception, Instance, Method, MethodBody, Script, Trait};
use ffdec_lib::flash::abc::types::traits::trait_convert::script_pack::script_packs;
use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::xfl::initializer_analysis::InitializerAnalysis;

#[expect(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn tag_bytes(id: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if payload.len() < 63 {
        let word = u32::from(id) << 6 | u32::try_from(payload.len()).unwrap();
        out.extend_from_slice(&word.to_le_bytes()[..2]);
    } else {
        let word = u32::from(id) << 6 | 63;
        out.extend_from_slice(&word.to_le_bytes()[..2]);
        out.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_le_bytes());
    }
    out.extend_from_slice(payload);
    out
}

#[expect(clippy::expect_used, reason = "test fixture sizes are tiny")]
fn swf_bytes(tags: &[Vec<u8>]) -> Vec<u8> {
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
    let file_size = u32::try_from(data.len()).expect("tiny fixture");
    data[4..8].copy_from_slice(&file_size.to_le_bytes());
    data
}

fn trait_record(name: u32, kind: u8, slot_or_disp: u32, type_or_target: u32) -> Trait {
    Trait {
        name,
        kind,
        slot_or_disp,
        type_or_target,
        value: 0,
        value_kind: 0,
        metadata: None,
    }
}

/// Builds the UIScrollBar initializer ABC: Button
/// instance with a `comp` slot and a `__setProp_comp_0`
/// method (guards + three literal sets + guards).
#[expect(
    clippy::expect_used,
    clippy::too_many_lines,
    reason = "hand-built bytecode fixture; sizes are tiny"
)]
fn fixture_abc() -> Abc {
    // strings: 1=fl.controls 2=Button 3=UIScrollBar 4=Object
    // 5=comp 6=__setProp_comp_0 7=direction 8=vertical
    // 9=scrollTargetName 10=target1 11=visible
    // 12=componentInspectorSetting 13=Error 14=e
    let strings: Vec<Vec<u8>> = [
        "",
        "fl.controls",
        "Button",
        "UIScrollBar",
        "Object",
        "comp",
        "__setProp_comp_0",
        "direction",
        "vertical",
        "scrollTargetName",
        "target1",
        "visible",
        "componentInspectorSetting",
        "Error",
        "e",
    ]
    .iter()
    .map(|s| s.as_bytes().to_vec())
    .collect();
    let multinames: Vec<Multiname> = (0..12_usize)
        .map(|i| {
            if i == 0 {
                Multiname::QName { ns: 0, name: 0 }
            } else {
                // name index: 1->2 Button, 2->3 UIScrollBar,
                // 3->4 Object, 4->5 comp, 5->6, 6->7, 7->9,
                // 8->11, 9->12, 10->13 Error, 11->14 e
                let name = [2, 3, 4, 5, 6, 7, 9, 11, 12, 13, 14][i - 1];
                Multiname::QName { ns: 1, name }
            }
        })
        .collect();
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings,
        namespaces: vec![(0, 0), (22, 1)],
        ns_sets: vec![vec![0]],
        multinames,
    };
    let method = || Method {
        return_type: 0,
        params: vec![],
        name: 0,
        flags: 0,
        optional: vec![],
        param_names: vec![],
    };
    // __setProp body with two exception ranges.
    let mut code: Vec<u8> = Vec::new();
    let mark = |code: &Vec<u8>| u32::try_from(code.len()).expect("tiny");
    code.extend_from_slice(&[0xD0, 0x66, 4, 0x26, 0x61, 9]); // guard true try
    code.extend_from_slice(&[0x10, 2, 0, 0]); // jump over handler (+2)
    let handler1 = mark(&mut code);
    code.extend_from_slice(&[0x63, 1]); // setlocal 1 (catch var, unused)
    for (mn, push) in [(6u8, vec![0x2C, 8]), (7, vec![0x2C, 10]), (8, vec![0x26])] {
        code.extend_from_slice(&[0xD0, 0x66, 4]);
        code.extend_from_slice(&push);
        code.extend_from_slice(&[0x61, mn]);
    }
    let guard2_start = mark(&mut code);
    code.extend_from_slice(&[0xD0, 0x66, 4, 0x27, 0x61, 9]); // guard false try
    code.extend_from_slice(&[0x10, 2, 0, 0]); // jump over handler (+2)
    let guard2_end = mark(&mut code);
    let handler2 = guard2_end;
    code.extend_from_slice(&[0x63, 1]); // setlocal 1 (catch var, unused)
    code.push(0x47);
    // Named catches (RealInspector guards use
    // `catch (e:Error) {}`): type multiname 10
    // (Error), variable multiname 11 (e).
    let exceptions = vec![
        Exception {
            from_offset: 0,
            to_offset: handler1 - 1,
            target_offset: handler1,
            type_name: 10,
            variable_name: 11,
        },
        Exception {
            from_offset: guard2_start,
            to_offset: guard2_end - 1,
            target_offset: handler2,
            type_name: 10,
            variable_name: 11,
        },
    ];
    Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![method(), method()],
        metadata: vec![],
        instances: vec![Instance {
            name: 1,
            super_name: 3,
            flags: 0,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: vec![],
            init_method: 0,
            traits: vec![
                trait_record(4, 0, 1, 2), // slot comp: UIScrollBar
                trait_record(5, 1, 0, 1), // method __setProp_comp_0
            ],
        }],
        classes: vec![ash_abc_core::structured::Class {
            init_method: 0,
            traits: vec![],
        }],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![trait_record(1, 4, 0, 0)],
        }],
        bodies: vec![
            MethodBody {
                method: 0,
                max_stack: 4,
                max_locals: 2,
                init_scope_depth: 0,
                max_scope_depth: 0,
                code: vec![0xD0, 0x46, 5, 0, 0x47],
                exceptions: vec![],
                traits: vec![],
            },
            MethodBody {
                method: 1,
                max_stack: 4,
                max_locals: 2,
                init_scope_depth: 0,
                max_scope_depth: 0,
                code,
                exceptions,
                traits: vec![],
            },
        ],
    }
}

#[test]
fn analyze_end_to_end_uiscrollbar() {
    let abc = fixture_abc();
    let abc_bytes = ash_abc_core::structured::encode_abc(&abc).expect("fixture encodes");
    let mut abc_payload: Vec<u8> = Vec::new();
    abc_payload.extend_from_slice(&1u32.to_le_bytes());
    abc_payload.push(0);
    abc_payload.extend_from_slice(&abc_bytes);
    // DefineSprite char 3 (UIScrollBar), empty-ish.
    let mut sprite: Vec<u8> = Vec::new();
    sprite.extend_from_slice(&3u16.to_le_bytes());
    sprite.extend_from_slice(&1u16.to_le_bytes());
    sprite.extend_from_slice(&tag_bytes(6, &[]));
    sprite.extend_from_slice(&tag_bytes(0, &[]));
    // PlaceObject2 at root: character 3, depth 1, name "comp".
    let mut place: Vec<u8> = vec![0x22];
    place.extend_from_slice(&1u16.to_le_bytes());
    place.extend_from_slice(&3u16.to_le_bytes());
    place.extend_from_slice(b"comp\0");
    // SymbolClass: (0, doc), (3, UIScrollBar)
    let mut symbols: Vec<u8> = Vec::new();
    symbols.extend_from_slice(&2u16.to_le_bytes());
    symbols.extend_from_slice(&0u16.to_le_bytes());
    symbols.extend_from_slice(b"fl.controls.Button\0");
    symbols.extend_from_slice(&3u16.to_le_bytes());
    symbols.extend_from_slice(b"fl.controls.UIScrollBar\0");
    let data = swf_bytes(&[
        tag_bytes(82, &abc_payload),
        tag_bytes(39, &sprite),
        tag_bytes(26, &place),
        tag_bytes(76, &symbols),
    ]);
    let swf = Swf::from_bytes(&data).expect("fixture swf");
    let abc_rc = swf.abc_list()[0].clone();
    let packs = script_packs(&abc_rc, 0, None);
    let analysis = InitializerAnalysis::analyze_as3_components(&swf, &packs, 0);
    assert!(
        !analysis.blocked_classes.contains("fl.controls.UIScrollBar"),
        "blocked: {:?}",
        analysis.blocked_classes
    );
    let by_owner = analysis
        .initializers
        .get("fl.controls.Button")
        .expect("owner initializers recorded");
    let by_instance = by_owner.get("comp").expect("comp instance recorded");
    let initializer = by_instance.get(&0).expect("frame 0 initializer");
    assert_eq!(
        initializer.values,
        vec![
            ("direction".to_string(), "vertical".to_string()),
            ("scrollTargetName".to_string(), "target1".to_string()),
            ("visible".to_string(), "true".to_string()),
        ]
    );
    assert_eq!(analysis.ignored_methods.len(), 1);
}

#[test]
fn analyze_smoke_no_components() {
    let swf = Swf::from_bytes(&swf_bytes(&[])).expect("fixture swf");
    let analysis = InitializerAnalysis::analyze_as3_components(&swf, &[], 0);
    assert!(analysis.components.is_empty());
    assert!(analysis.initializers.is_empty());
    assert!(!analysis.is_component(3));
}
