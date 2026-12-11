//! Symbolic ABC dump: golden slice of a blessed SWF, malformed
//! input, CLI wiring, and order-independence under pool/method
//! reordering.

use std::collections::HashMap;
use std::path::PathBuf;

use swf::avm2::types::{
    AbcFile, Class, ConstantPool, DefaultValue, Index, Instance, Method, MethodBody, MethodFlags,
    MethodParam, Multiname, Namespace, Script, Trait, TraitKind,
};
use swf_inspect::abc_symbolic::{render_symbolic_abc, render_symbolic_bytes, render_symbolic_unit};
use swf_inspect::model::parse_bytes;

use crate::fixture::{rich_swf, temp_path, Variant};

#[test]
fn blessed_frame2_golden_slice() {
    let path: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/blessed/cases/spark-hello-world/output.swf");
    if !path.exists() {
        return; // corpus not checked out next to the crate
    }
    let bytes = std::fs::read(&path).unwrap();
    let swf = parse_bytes(&bytes).unwrap();
    let (_, unit) = swf
        .abc_units()
        .into_iter()
        .find(|(_, u)| u.name.as_deref() == Some("frame2"))
        .expect("frame2 unit");
    let text = render_symbolic_unit(unit).expect("render frame2 symbolically");

    // Header census (frame2 of spark-hello-world).
    let header = text.lines().next().expect("header line");
    assert_eq!(
        header,
        "abc 46.16 methods=16290 classes=922 scripts=858 bodies=15000"
    );
    // Golden slice: first script + trait, first class, first method.
    for golden in [
        "script#0 init=script0.init traits=1",
        "  trait#0 Class QName(Package(\"mx.core\"):\"IVisualElementContainer\") slot=0 class=QName(Package(\"mx.core\"):\"IVisualElementContainer\") final=false override=false",
        "class#0 name=QName(Package(\"mx.core\"):\"IVisualElementContainer\") super=* sealed=true final=false iface=true prot=- ifaces=[]",
        "method#0 script0.init\n  sig name=<null> ret=* params=[] flags=MethodFlags(0x0)\n  body stack=2 locals=1 init_scope=1 max_scope=2\n    0: 0xd0 GetLocal { index: 0 }\n    1: 0x30 PushScope\n    2: 0x5d Multiname([Package(\"mx.core\")]:\"IVisualElementContainer\")\n    3: 0x20 PushNull\n    4: 0x58 QName(Package(\"mx.core\"):\"IVisualElementContainer\")\n    5: 0x68 QName(Package(\"mx.core\"):\"IVisualElementContainer\")\n    6: 0x47 ReturnVoid\n  tail=0",
    ] {
        assert!(text.contains(golden), "frame2 dump contains:\n{golden}");
    }
}

#[test]
fn malformed_abc_bytes_are_errors_not_panics() {
    for data in [&[][..], &[0x10, 0x00], &[0xff; 64]] {
        let err = render_symbolic_bytes(data).expect_err("malformed ABC must err");
        assert!(!err.to_string().is_empty(), "error text present");
    }
}

#[test]
fn cli_abc_symbolic_flag_and_malformed_unit() {
    // Good ABC: symbolic section prints, summary section does not.
    let good = temp_path("symbolic-good.swf");
    std::fs::write(&good, rich_swf(&Variant::default())).unwrap();
    let mut out = String::new();
    let mut err = String::new();
    let code = swf_inspect::cli::run(
        &[
            "dump".to_owned(),
            good.to_string_lossy().into_owned(),
            "--abc-symbolic".to_owned(),
        ],
        &mut out,
        &mut err,
    );
    assert_eq!(code, 0, "stderr: {err}");
    assert!(out.contains("abc_symbolic_units: 1"), "out:\n{out}");
    assert!(out.contains("script#0 init="), "out:\n{out}");
    assert!(out.contains("\"Main\""), "out:\n{out}");
    assert!(!out.contains("abc0:body0:"), "summary leaked:\n{out}");

    // Malformed ABC payload: per-unit error line, exit still 0.
    let bad_variant = Variant {
        abc: vec![0xff, 0xff, 0xff],
        ..Variant::default()
    };
    let bad = temp_path("symbolic-bad.swf");
    std::fs::write(&bad, rich_swf(&bad_variant)).unwrap();
    let mut out = String::new();
    let mut err = String::new();
    let code = swf_inspect::cli::run(
        &[
            "dump".to_owned(),
            bad.to_string_lossy().into_owned(),
            "--abc-symbolic".to_owned(),
        ],
        &mut out,
        &mut err,
    );
    assert_eq!(code, 0, "stderr: {err}");
    assert!(out.contains("symbolic error"), "out:\n{out}");
    let _ = std::fs::remove_file(&good);
    let _ = std::fs::remove_file(&bad);
}

// --- Order-independence fixture -------------------------------------
//
// One logical ABC (pkg.Foo + pkg.Bar, a trait method with a string
// default, and an unowned closure) built twice: forward intern
// order vs reversed string/multiname pools and reversed method
// table. The symbolic renderings must be identical.

fn idx_string(v: u32) -> Index<String> {
    Index::new(v)
}
fn idx_ns(v: u32) -> Index<Namespace> {
    Index::new(v)
}
fn idx_mn(v: u32) -> Index<Multiname> {
    Index::new(v)
}
fn idx_method(v: u32) -> Index<Method> {
    Index::new(v)
}
fn idx_class(v: u32) -> Index<Class> {
    Index::new(v)
}

#[allow(
    clippy::too_many_lines,
    reason = "order-independence fixture: one logical ABC built two ways in a single place"
)]
fn build_abc(reverse: bool) -> AbcFile {
    // Strings: forward [pkg Foo Bar make dflt x], reverse reversed.
    let mut logical_strings: Vec<&[u8]> = vec![b"pkg", b"Foo", b"Bar", b"make", b"dflt", b"x"];
    if reverse {
        logical_strings.reverse();
    }
    let mut write_of: HashMap<&str, u32> = HashMap::new();
    let mut strings: Vec<Vec<u8>> = Vec::new();
    for (i, s) in logical_strings.iter().enumerate() {
        let name = std::str::from_utf8(s).unwrap_or("");
        let wire = u32::try_from(i + 1).unwrap_or(0);
        write_of.insert(name, wire);
        strings.push(s.to_vec());
    }
    let s_idx = |name: &str| idx_string(write_of.get(name).copied().unwrap_or(0));

    // Multinames: [FooQ, BarQ, makeQ], optionally reversed.
    let qname = |name: &str| Multiname::QName {
        namespace: idx_ns(1),
        name: s_idx(name),
    };
    let mut logical_mns: Vec<(&str, Multiname)> = vec![
        ("Foo", qname("Foo")),
        ("Bar", qname("Bar")),
        ("make", qname("make")),
    ];
    if reverse {
        logical_mns.reverse();
    }
    let mut mn_of: HashMap<&str, u32> = HashMap::new();
    let mut multinames: Vec<Multiname> = Vec::new();
    for (i, (key, mn)) in logical_mns.into_iter().enumerate() {
        mn_of.insert(key, u32::try_from(i + 1).unwrap_or(0));
        multinames.push(mn);
    }
    let mn_idx = |key: &str| idx_mn(mn_of.get(key).copied().unwrap_or(0));

    // Methods: logical order, optionally reversed table.
    let mut logical_methods: Vec<&str> = vec![
        "script_foo",
        "foo_iinit",
        "foo_make",
        "closure",
        "script_bar",
        "bar_iinit",
    ];
    if reverse {
        logical_methods.reverse();
    }
    let mut pos_of: HashMap<&str, u32> = HashMap::new();
    for (i, name) in logical_methods.iter().enumerate() {
        pos_of.insert(name, u32::try_from(i).unwrap_or(0));
    }
    let m_pos = |name: &str| idx_method(pos_of.get(name).copied().unwrap_or(0));

    let plain = |name_idx: Index<String>| Method {
        name: name_idx,
        params: vec![],
        return_type: idx_mn(0),
        flags: MethodFlags::empty(),
        body: None,
    };
    let mut methods: Vec<Method> = Vec::new();
    for name in &logical_methods {
        methods.push(match *name {
            "foo_make" => Method {
                name: s_idx("make"),
                params: vec![MethodParam {
                    name: None,
                    kind: mn_idx("Foo"),
                    default_value: Some(DefaultValue::String(s_idx("dflt"))),
                }],
                return_type: mn_idx("Foo"),
                flags: MethodFlags::empty(),
                body: None,
            },
            _ => plain(idx_string(0)),
        });
    }

    let body = |method_name: &str, code: Vec<u8>| MethodBody {
        method: m_pos(method_name),
        max_stack: 2,
        num_locals: 1,
        init_scope_depth: 1,
        max_scope_depth: 2,
        code,
        exceptions: vec![],
        traits: vec![],
    };
    let u30 = |v: u32| u8::try_from(v).unwrap_or(0xff);
    let closure_pos = pos_of.get("closure").copied().unwrap_or(0);
    // Bodies in logical order regardless of method-table order.
    let method_bodies: Vec<MethodBody> = vec![
        body(
            "script_foo",
            vec![
                0x58,
                0x00,
                0x60,
                u30(mn_of.get("Bar").copied().unwrap_or(0)),
                0x40,
                u30(closure_pos),
                0x2c,
                u30(write_of.get("x").copied().unwrap_or(0)),
                0x47,
            ],
        ),
        body("foo_iinit", vec![0x47]),
        body(
            "foo_make",
            vec![0x2c, u30(write_of.get("x").copied().unwrap_or(0)), 0x48],
        ),
        body("closure", vec![0x2d, 0x01, 0x47]),
        body("script_bar", vec![0x58, 0x01, 0x47]),
        body("bar_iinit", vec![0x47]),
    ];

    let tclass = |mn: Index<Multiname>, ci: u32| Trait {
        name: mn,
        kind: TraitKind::Class {
            slot_id: 1,
            class: idx_class(ci),
        },
        metadata: vec![],
        is_final: false,
        is_override: false,
    };
    let inst = |name: Index<Multiname>, init: Index<Method>, traits: Vec<Trait>| Instance {
        name,
        super_name: idx_mn(0),
        is_sealed: true,
        is_final: false,
        is_interface: false,
        protected_namespace: None,
        interfaces: vec![],
        init_method: init,
        traits,
    };

    AbcFile {
        major_version: 46,
        minor_version: 16,
        constant_pool: ConstantPool {
            ints: vec![7],
            uints: vec![],
            doubles: vec![],
            strings,
            namespaces: vec![Namespace::Package(idx_string(
                write_of.get("pkg").copied().unwrap_or(0),
            ))],
            namespace_sets: vec![],
            multinames,
        },
        methods,
        metadata: vec![],
        instances: vec![
            inst(
                mn_idx("Foo"),
                m_pos("foo_iinit"),
                vec![Trait {
                    name: mn_idx("make"),
                    kind: TraitKind::Method {
                        disp_id: 1,
                        method: m_pos("foo_make"),
                    },
                    metadata: vec![],
                    is_final: false,
                    is_override: false,
                }],
            ),
            inst(mn_idx("Bar"), m_pos("bar_iinit"), vec![]),
        ],
        classes: vec![
            Class {
                init_method: m_pos("foo_iinit"),
                traits: vec![],
            },
            Class {
                init_method: m_pos("bar_iinit"),
                traits: vec![],
            },
        ],
        scripts: vec![
            Script {
                init_method: m_pos("script_foo"),
                traits: vec![tclass(mn_idx("Foo"), 0)],
            },
            Script {
                init_method: m_pos("script_bar"),
                traits: vec![tclass(mn_idx("Bar"), 1)],
            },
        ],
        method_bodies,
    }
}

#[test]
fn render_is_pool_and_method_order_independent() {
    let forward = build_abc(false);
    let reversed = build_abc(true);
    let a = render_symbolic_abc(&forward);
    let b = render_symbolic_abc(&reversed);
    assert_eq!(a, b, "forward:\n{a}\nreversed:\n{b}");
    // Resolved-text spot checks (not just equality of two renders).
    for needle in [
        "QName(Package(\"pkg\"):\"Foo\")",
        "QName(Package(\"pkg\"):\"make\")",
        "\"dflt\"",
        "closure#",
    ] {
        assert!(a.contains(needle), "render contains {needle}:\n{a}");
    }
}
