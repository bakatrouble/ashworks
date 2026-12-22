// SPDX-License-Identifier: LGPL-3.0-or-later
//! CLI valve fixtures: every valve case in the crate README, driven
//! through the real `abc-transplant` binary on synthetic SWFs built
//! in-place. Each case must exit 3 (valve: fall back to FFDec) and
//! write no output file.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use ash_swf::raw::TAG_DO_ABC2;
use ash_swf::raw::{HeaderForm, TagOut, assemble_zlib};
use ash_transplant_lib::doabc::join_doabc2;
use std::path::{Path, PathBuf};
use std::process::Command;
use swf::avm2::types::{
    AbcFile, Class, ConstantPool, Index, Instance, Method, MethodBody, MethodFlags, Multiname,
    Namespace, Script, Trait, TraitKind,
};
use swf::avm2::write::Writer;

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

fn method(name: u32) -> Method {
    Method {
        name: idx_string(name),
        params: vec![],
        return_type: idx_mn(0),
        flags: MethodFlags::empty(),
        body: None,
    }
}

fn body(m: u32, code: Vec<u8>) -> MethodBody {
    MethodBody {
        method: idx_method(m),
        max_stack: 1,
        num_locals: 1,
        init_scope_depth: 0,
        max_scope_depth: 1,
        code,
        exceptions: vec![],
        traits: vec![],
    }
}

fn tclass(name: u32, ci: u32) -> Trait {
    Trait {
        name: idx_mn(name),
        kind: TraitKind::Class {
            slot_id: 1,
            class: idx_class(ci),
        },
        metadata: vec![],
        is_final: false,
        is_override: false,
    }
}

fn inst(name: u32, init: u32) -> Instance {
    Instance {
        name: idx_mn(name),
        super_name: idx_mn(0),
        is_sealed: true,
        is_final: false,
        is_interface: false,
        protected_namespace: None,
        interfaces: vec![],
        init_method: idx_method(init),
        traits: vec![],
    }
}

/// PoolDomain with strings `pkg` + `names`, one Package namespace, and one
/// QName multiname per name (wire indices 1..).
fn pool(names: &[&[u8]]) -> ConstantPool {
    let mut strings = vec![b"pkg".to_vec()];
    strings.extend(names.iter().map(|n| n.to_vec()));
    ConstantPool {
        ints: vec![],
        uints: vec![],
        doubles: vec![],
        strings,
        namespaces: vec![Namespace::Package(idx_string(1))],
        namespace_sets: vec![],
        multinames: names
            .iter()
            .enumerate()
            .map(|(i, _)| Multiname::QName {
                namespace: idx_ns(1),
                name: idx_string(u32::try_from(i + 2).unwrap_or(0)),
            })
            .collect(),
    }
}

/// Two-script app: pkg.Foo (script/class 0, methods 0-1), pkg.Bar
/// (script/class 1, methods 2-3). Mirrors the unit-test fixture.
fn two_class_app() -> AbcFile {
    AbcFile {
        major_version: 46,
        minor_version: 16,
        constant_pool: pool(&[b"Foo", b"Bar"]),
        methods: vec![method(0), method(0), method(0), method(0)],
        metadata: vec![],
        instances: vec![inst(1, 1), inst(2, 3)],
        classes: vec![
            Class {
                init_method: idx_method(1),
                traits: vec![],
            },
            Class {
                init_method: idx_method(3),
                traits: vec![],
            },
        ],
        scripts: vec![
            Script {
                init_method: idx_method(0),
                traits: vec![tclass(1, 0)],
            },
            Script {
                init_method: idx_method(2),
                traits: vec![tclass(2, 1)],
            },
        ],
        method_bodies: vec![
            body(0, vec![0x58, 0x00]),
            body(1, vec![]),
            body(2, vec![0x58, 0x01]),
            body(3, vec![]),
        ],
    }
}

/// Fresh ABC defining only pkg.Bar (single method 0, no bodies).
fn fresh_bar() -> AbcFile {
    AbcFile {
        major_version: 46,
        minor_version: 16,
        constant_pool: pool(&[b"Bar"]),
        methods: vec![method(0)],
        metadata: vec![],
        instances: vec![inst(1, 0)],
        classes: vec![Class {
            init_method: idx_method(0),
            traits: vec![],
        }],
        scripts: vec![Script {
            init_method: idx_method(0),
            traits: vec![tclass(1, 0)],
        }],
        method_bodies: vec![],
    }
}

fn write_swf(path: &Path, abc: &AbcFile) {
    let mut abc_bytes = Vec::new();
    Writer::new(&mut abc_bytes)
        .write(abc.clone())
        .expect("serialize ABC");
    let payload = join_doabc2(0, b"frame1", &abc_bytes);
    let header = ash_swf::roundtrip::test_header(swf::Compression::Zlib);
    let tags = [TagOut::borrowed(TAG_DO_ABC2, HeaderForm::Long, &payload)];
    let bytes = assemble_zlib(&header, &tags).expect("assemble SWF");
    std::fs::write(path, bytes).expect("write SWF");
}

fn transplant_bin() -> PathBuf {
    if let Ok(p) = std::env::var("CARGO_BIN_EXE_ash-transplant") {
        return PathBuf::from(p);
    }
    if let Ok(dir) = std::env::var("CARGO_TARGET_DIR") {
        return PathBuf::from(dir).join("debug/ash-transplant");
    }
    PathBuf::from(format!(
        "{}{}",
        manifest_dir().display(),
        "/../../target/debug/ash-transplant"
    ))
}

/// Run one valve case: exit code 3, `VALVE` on stderr, no output file.
fn assert_valve(case: &str, app: &AbcFile, fresh: &AbcFile) {
    let dir = std::env::temp_dir().join(format!(
        "abc-transplant-valves-{case}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create case dir");
    let app_path = dir.join("app.swf");
    let fresh_path = dir.join("fresh.swf");
    let out_path = dir.join("patched.swf");
    write_swf(&app_path, app);
    write_swf(&fresh_path, fresh);

    let out = Command::new(transplant_bin())
        .args(["--app"])
        .arg(&app_path)
        .args(["--main", "frame1", "--replace"])
        .arg(&fresh_path)
        .args(["-o"])
        .arg(&out_path)
        .output()
        .expect("run abc-transplant");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        out.status.code(),
        Some(3),
        "case {case}: expected valve exit 3, stderr: {stderr}"
    );
    assert!(
        stderr.contains("VALVE"),
        "case {case}: expected VALVE diagnostic, stderr: {stderr}"
    );
    assert!(
        !out_path.exists(),
        "case {case}: output file written despite valve"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn version_mismatch_valves() {
    let mut fresh = fresh_bar();
    fresh.major_version = 45; // app is 46.16
    assert_valve("version-mismatch", &two_class_app(), &fresh);
}

#[test]
fn dangling_class_ref_valves() {
    let mut app = two_class_app();
    // Foo's surviving iinit news Bar's class, deleted by the transplant.
    app.method_bodies[1].code = vec![0x58, 0x01];
    assert_valve("dangling-class", &app, &fresh_bar());
}

#[test]
fn dangling_method_ref_valves() {
    let mut app = two_class_app();
    // Foo's surviving iinit callstatics Bar's doomed init.
    app.method_bodies[1].code = vec![0x44, 0x03, 0x01];
    assert_valve("dangling-method", &app, &fresh_bar());
}

#[test]
fn bad_fresh_index_valves() {
    let mut fresh = fresh_bar();
    // Script init indexes no method in the fresh table (len 1).
    fresh.scripts[0].init_method = idx_method(99);
    assert_valve("bad-fresh-index", &two_class_app(), &fresh);
}

#[test]
fn unsupported_operand_valves() {
    let mut fresh = fresh_bar();
    // pushdecimal 1 (0x33): version-gated numeric pool, unrepresentable
    // on 46.16; a nonzero operand valves the merge.
    fresh.method_bodies = vec![body(0, vec![0x33, 0x01, 0x47])];
    assert_valve("unsupported-operand", &two_class_app(), &fresh);
}

#[test]
fn verify_failure_valves() {
    let mut fresh = fresh_bar();
    // jump +1 lands mid-instruction (inside pushstring): newly broken
    // only after the merge (the app input has no such body).
    fresh.method_bodies = vec![body(0, vec![0x10, 0x01, 0x00, 0x00, 0x2c, 0x01, 0x47])];
    assert_valve("verify-failure", &two_class_app(), &fresh);
}

#[test]
fn non_qname_class_name_valves() {
    let mut fresh = fresh_bar();
    // Bar defined under a Multiname instead of a QName.
    fresh.constant_pool.namespace_sets = vec![vec![idx_ns(1)]];
    fresh.constant_pool.multinames[0] = Multiname::Multiname {
        namespace_set: Index::new(1),
        name: idx_string(2),
    };
    assert_valve("non-qname-class", &two_class_app(), &fresh);
}

/// Package dir at run time (`CARGO_MANIFEST_DIR` is set by cargo
/// test/nextest for the test binary; never bake it at compile time,
/// so reflink-copied target dirs reuse binaries without stale
/// checkout paths). Fallback for direct binary execution: nearest
/// cwd ancestor holding a `Cargo.toml`.
fn manifest_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        return PathBuf::from(dir);
    }
    let mut dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    loop {
        if dir.join("Cargo.toml").is_file() {
            return dir;
        }
        assert!(
            dir.pop(),
            "CARGO_MANIFEST_DIR unset and no Cargo.toml above cwd; run via cargo test/nextest"
        );
    }
}
