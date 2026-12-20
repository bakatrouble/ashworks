//! Synthetic SWF/ABC fixture builders for the
//! `ffdec-cli` unit tests, following the tag/ABC
//! building patterns of the `ffdec-lib` exporter and
//! batch tests (`ash_abc_core::structured::encode_abc` over a
//! hand-built constant pool).

use std::path::PathBuf;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Method, MethodBody, Script, Trait};

/// Unique scratch directory for one test.
pub fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ffdec-cli-test-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// One tag record (short form below 63 payload bytes,
/// long form above), mirroring the `ffdec-lib` tests.
#[expect(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
pub fn tag_bytes(id: u16, payload: &[u8]) -> Vec<u8> {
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

/// FWS v10 container: 4-byte rect, 24 fps, the given
/// tags, End tag. Same header bytes as the `ffdec-lib`
/// AS3 exporter tests.
#[expect(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
pub fn swf_with_tags(tags: &[Vec<u8>]) -> Vec<u8> {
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
    data
}

/// FileAttributes tag (id 69) with actionScript3 set.
pub fn file_attributes_as3() -> Vec<u8> {
    tag_bytes(69, &[0x08, 0, 0, 0])
}

/// Strings: 0="" 1=pack 2=Foo 3=Main 4=Snd 5=void
/// 6=Object. Multinames: 1=pack::Foo 2=pack::Main
/// 3=pack::Snd 4=void 5=Object. Three bodies on
/// methods 0..3 (returnvoid; pushbyte 5/returnvoid;
/// returnvoid). With `broken_body`, the middle body is
/// a single invalid opcode (0xFF) so batch decompile
/// records a per-body failure.
pub fn fixture_abc(broken_body: bool) -> Abc {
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
    let middle = if broken_body {
        // newobject arg_count=9999 with max_stack=2: the
        // arguments can never be on the operand stack, so
        // conversion fails typed (port arg-count guard;
        // Java pops into EmptyStackException). A genuine
        // conversion failure under Java semantics — unlike
        // an out-of-range jump target, which Java's
        // fixJumps prelude legitimately drops and the body
        // then converts.
        vec![0x55, 0x8F, 0x4E, 0x47]
    } else {
        vec![0x24, 5, 0x47]
    };
    let bodies = vec![body(0, vec![0x47]), body(1, middle), body(2, vec![0x47])];
    let method_trait = |name: u32, method: u32| Trait {
        name,
        kind: 1,
        slot_or_disp: 0,
        type_or_target: method,
        value: 0,
        value_kind: 0,
        metadata: None,
    };
    Abc {
        minor: 16,
        major: 46,
        pool,
        methods,
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![method_trait(1, 1), method_trait(2, 2)],
        }],
        bodies,
    }
}

/// DoABC tag (id 72, raw ABC payload) for a fixture ABC.
#[expect(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
pub fn doabc_tag(abc: &Abc) -> Vec<u8> {
    let bytes = ash_abc_core::structured::encode_abc(abc).unwrap();
    tag_bytes(72, &bytes)
}

/// DoABC2 tag (id 82) for a fixture ABC: UI32 flags
/// + NUL-terminated name + raw ABC payload.
#[expect(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
pub fn doabc2_tag(abc: &Abc, name: &str) -> Vec<u8> {
    let mut payload: Vec<u8> = Vec::new();
    payload.extend_from_slice(&0u32.to_le_bytes());
    payload.extend_from_slice(name.as_bytes());
    payload.push(0);
    payload.extend_from_slice(&ash_abc_core::structured::encode_abc(abc).unwrap());
    tag_bytes(82, &payload)
}

/// AS3 SWF carrying the fixture ABC (one DoABC block,
/// three bodies, pack::Foo + pack::Main functions).
pub fn swf_with_abc(broken_body: bool) -> Vec<u8> {
    let abc = fixture_abc(broken_body);
    swf_with_tags(&[file_attributes_as3(), doabc_tag(&abc)])
}

/// Sloppy ABC: namespace set 1
/// repeats entry 1, the script carries an
/// auto-id slot trait, and method 1's body has
/// an auto-id activation slot targeted by a
/// numeric `setslot 1`. Expected warnings:
/// duplicate-ns-set x1, auto-slot x2,
/// slot-operand-to-auto x1.
pub fn swf_with_sloppy_abc() -> Vec<u8> {
    let mut abc = fixture_abc(false);
    abc.pool.ns_sets = vec![vec![0], vec![1, 1]];
    abc.pool
        .multinames
        .push(Multiname::Multiname { ns_set: 1, name: 3 });
    abc.pool.strings.push(b"amount".to_vec());
    abc.pool
        .multinames
        .push(Multiname::QName { ns: 1, name: 7 });
    let amount_name = u32::try_from(abc.pool.multinames.len() - 1).unwrap_or(0);
    abc.scripts[0].traits.push(Trait {
        name: 3,
        kind: 0,
        slot_or_disp: 0,
        type_or_target: 5,
        value: 0,
        value_kind: 0,
        metadata: None,
    });
    // newactivation; dup; setlocal 2; pushbyte 0;
    // setslot 1; returnvoid
    abc.bodies[1].code = vec![0x2A, 0x2B, 0x94, 0x24, 0, 0x6D, 1, 0x47];
    abc.bodies[1].max_locals = 4;
    abc.bodies[1].init_scope_depth = 8;
    abc.bodies[1].max_scope_depth = 10;
    abc.bodies[1].traits = vec![Trait {
        name: amount_name,
        kind: 0,
        slot_or_disp: 0,
        type_or_target: 5,
        value: 0,
        value_kind: 0,
        metadata: None,
    }];
    swf_with_tags(&[file_attributes_as3(), doabc_tag(&abc)])
}

/// Fixture ABC plus one orphan body (method 3 is
/// referenced by no script, trait, or initializer):
/// `newobject` arg_count=9999 with max_stack=2, the
/// same broken shape as the fixture's broken middle
/// body. Java's exporter never converts orphan
/// bodies, so `check` must ignore this one.
pub fn swf_with_orphan_broken_abc() -> Vec<u8> {
    let mut abc = fixture_abc(false);
    abc.methods.push(Method {
        return_type: 4,
        params: vec![],
        name: 3,
        flags: 0,
        optional: vec![],
        param_names: vec![],
    });
    abc.bodies.push(MethodBody {
        method: 3,
        max_stack: 2,
        max_locals: 2,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: vec![0x55, 0x8F, 0x4E, 0x47],
        exceptions: vec![],
        traits: vec![],
    });
    swf_with_tags(&[file_attributes_as3(), doabc_tag(&abc)])
}

/// AS3 SWF without any DoABC block.
pub fn swf_without_abc() -> Vec<u8> {
    swf_with_tags(&[file_attributes_as3()])
}

/// Minimal timeline SWF (background color, a placed
/// PlaceObject2, a frame label) for the XFL decompile
/// test; pattern of the `ffdec-lib` XFL export tests.
/// Has no FileAttributes AS3 flag, so the CS6 converter
/// default rejects it and the MX2004 fallback applies.
pub fn minimal_timeline_swf() -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    body.extend(tag_bytes(9, &[0xFF, 0x00, 0x00]));
    let mut place: Vec<u8> = vec![0x06];
    place.extend(5_u16.to_le_bytes());
    place.extend(1_u16.to_le_bytes());
    place.extend([0x00, 0x01, 0x00]);
    body.extend(tag_bytes(26, &place));
    body.extend(tag_bytes(1, &[]));
    let mut label = b"start\0".to_vec();
    label.push(0);
    body.extend(tag_bytes(43, &label));
    body.extend(tag_bytes(1, &[]));
    body.extend(tag_bytes(0, &[]));

    let mut out: Vec<u8> = Vec::new();
    out.extend(b"FWS");
    out.push(10);
    #[expect(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
    let total = u32::try_from(8 + 2 + 2 + 2 + body.len()).unwrap();
    out.extend(total.to_le_bytes());
    out.extend([0x08, 0x00]);
    out.extend(0x1800_u16.to_le_bytes());
    out.extend(2_u16.to_le_bytes());
    out.extend(body);
    out
}

/// Garbage bytes that are not a SWF at all.
pub fn garbage_bytes() -> Vec<u8> {
    b"this is not a swf file".to_vec()
}
