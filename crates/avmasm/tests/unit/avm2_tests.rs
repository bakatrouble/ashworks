//! AVM2 disassembly: per-family rendering over hand-built ABC
//! fixtures, malformed-input handling, and a structural slice of
//! the blessed spark-hello-world SWF.

use ash_avmasm::{RenderOptions, format_bytes_cell, render_avm2_bytes, render_avm2_unit};
use std::path::PathBuf;
use swf::avm2::types::{
    AbcFile, ConstantPool, Exception, Index, Method, MethodBody, MethodFlags, Multiname, Namespace,
};

fn idx<T>(wire: u32) -> Index<T> {
    Index(wire, std::marker::PhantomData)
}

/// Minimal pool: string#1 "main", multiname#1 QName(Package(""):"run"),
/// multiname#2 QName(Package("com.example"):"Thing"), int#1 = 42.
fn fixture_abc(code: Vec<u8>) -> AbcFile {
    let pool = ConstantPool {
        ints: vec![42],
        uints: Vec::new(),
        doubles: vec![2.5],
        strings: vec![
            b"main".to_vec(),
            b"run".to_vec(),
            b"com.example".to_vec(),
            b"Thing".to_vec(),
            Vec::new(),
        ],
        namespaces: vec![Namespace::Package(idx(3)), Namespace::Package(idx(5))],
        namespace_sets: Vec::new(),
        multinames: vec![
            Multiname::QName {
                namespace: idx(2),
                name: idx(2),
            },
            Multiname::QName {
                namespace: idx(1),
                name: idx(4),
            },
        ],
    };
    AbcFile {
        major_version: 46,
        minor_version: 16,
        constant_pool: pool,
        methods: vec![Method {
            name: idx(1),
            params: Vec::new(),
            return_type: idx(0),
            flags: MethodFlags::empty(),
            body: None,
        }],
        metadata: Vec::new(),
        instances: Vec::new(),
        classes: Vec::new(),
        scripts: Vec::new(),
        method_bodies: vec![MethodBody {
            method: idx(0),
            max_stack: 3,
            num_locals: 2,
            init_scope_depth: 1,
            max_scope_depth: 2,
            code,
            exceptions: Vec::new(),
            traits: Vec::new(),
        }],
    }
}

#[test]
fn locals_and_pushes_render_with_cells() {
    // getlocal0 pushbyte 5 setlocal1 pushstring#1 returnvoid
    let code = vec![0xd0, 0x24, 5, 0xd5, 0x2c, 1, 0x47];
    let text = render_avm2_unit(&fixture_abc(code), &RenderOptions::default());
    assert!(text.contains("0000 [d0]"), "addr+cell:\n{text}");
    assert!(text.contains("getlocal0"), "getlocal0:\n{text}");
    assert!(text.contains("pushbyte 5"), "pushbyte:\n{text}");
    assert!(text.contains("setlocal1"), "setlocal1:\n{text}");
    assert!(text.contains("pushstring \"main\""), "pushstring:\n{text}");
    assert!(text.contains("returnvoid"), "returnvoid:\n{text}");
    assert!(text.contains("; body method=0"), "header:\n{text}");
}

#[test]
fn numeric_pool_pushes_resolve() {
    // pushint#1 pushdouble#1 returnvoid
    let code = vec![0x2d, 1, 0x2f, 1, 0x47];
    let text = render_avm2_unit(&fixture_abc(code), &RenderOptions::default());
    assert!(text.contains("pushint 42"), "pushint:\n{text}");
    assert!(text.contains("pushdouble 2.5"), "pushdouble:\n{text}");
}

#[test]
fn multiname_and_call_operands_resolve() {
    // findpropstrict #2, pushnull, callproperty #2 argc=0... use
    // getproperty #1 (0x66 mn), callproperty #1 argc 2 (0x46 mn 02)
    let code = vec![0x5d, 2, 0x66, 1, 0x46, 1, 2, 0x47];
    let text = render_avm2_unit(&fixture_abc(code), &RenderOptions::default());
    assert!(
        text.contains("findpropstrict QName(PackageNamespace(\"com.example\"),\"Thing\")"),
        "findpropstrict:\n{text}"
    );
    assert!(text.contains("callproperty"), "callproperty:\n{text}");
    assert!(text.contains(", 2"), "argc operand:\n{text}");
}

#[test]
fn branch_targets_get_labels() {
    // jump +2 (0x10) over pushbyte 9, then returnvoid
    let code = vec![0x10, 2, 0, 0, 0x24, 9, 0x47];
    let text = render_avm2_unit(&fixture_abc(code), &RenderOptions::default());
    assert!(text.contains("jump ofs0006"), "jump target:\n{text}");
    assert!(text.contains("ofs0006:"), "label line:\n{text}");
}

#[test]
fn lookupswitch_cases_render() {
    // lookupswitch default=+0 cases=[0]
    let code = vec![0x1b, 0, 0, 0, 0, 0, 0, 0, 0x47];
    let text = render_avm2_unit(&fixture_abc(code), &RenderOptions::default());
    assert!(text.contains("lookupswitch"), "switch:\n{text}");
    assert!(text.contains('['), "case list:\n{text}");
}

#[test]
fn exception_table_renders() {
    let mut abc = fixture_abc(vec![0xd0, 0x47]);
    abc.method_bodies[0].exceptions = vec![Exception {
        from_offset: 0,
        to_offset: 1,
        target_offset: 1,
        variable_name: idx(1),
        type_name: idx(2),
    }];
    let text = render_avm2_unit(&abc, &RenderOptions::default());
    assert!(
        text.contains("; exc#0 from=ofs0000 to=ofs0001 target=ofs0001"),
        "exc:\n{text}"
    );
    assert!(text.contains("\"Thing\""), "exc type:\n{text}");
}

#[test]
fn unknown_opcode_decodes_bare_and_tail_reported() {
    // 0xFF is not a modeled AVM2 opcode; then a truncated pushstring.
    let code = vec![0xff, 0x2c];
    let text = render_avm2_unit(&fixture_abc(code), &RenderOptions::default());
    assert!(text.contains(".byteff"), "bare byte:\n{text}");
    assert!(text.contains("; tail=1"), "tail:\n{text}");
}

#[test]
fn malformed_abc_bytes_are_errors_not_panics() {
    for data in [&[][..], &[0x10, 0x00], &[0xff; 64]] {
        let err =
            render_avm2_bytes(data, &RenderOptions::default()).expect_err("malformed ABC must err");
        assert!(!err.is_empty(), "error text present");
    }
}

#[test]
fn bytes_cell_truncates_past_30_columns() {
    let short = format_bytes_cell(&[0x01, 0x02]);
    assert_eq!(short, "[01 02]");
    let long: Vec<u8> = (0u8..20).collect();
    let cell = format_bytes_cell(&long);
    assert_eq!(cell.len(), 30, "cell padded/truncated to 30: {cell}");
    assert!(cell.ends_with("..."), "ellipsis: {cell}");
}

#[test]
fn blessed_spark_structural_slice() {
    let path: PathBuf =
        crate::manifest_dir().join("../../tests/blessed/cases/spark-hello-world/output.swf");
    if !path.exists() {
        return; // corpus not checked out next to the crate
    }
    let data = std::fs::read(&path).expect("read blessed swf");
    let swf = ash_inspect::model::parse_bytes(&data).expect("parse blessed swf");
    let units = swf.abc_units();
    assert!(!units.is_empty(), "spark has ABC units");
    let text =
        render_avm2_bytes(&units[0].1.data, &RenderOptions::default()).expect("render frame1");
    assert!(
        text.contains("getlocal0"),
        "first insn:\n{}",
        first_lines(&text)
    );
    assert!(text.contains("pushscope"), "pushscope present");
    assert!(text.contains("; body method="), "body headers present");
    assert!(
        text.lines()
            .filter(|l| l.contains("findpropstrict"))
            .count()
            > 10,
        "many resolved findpropstrict lines"
    );
}

fn stats_text(abc: &AbcFile) -> String {
    render_avm2_unit(abc, &RenderOptions { stats: true })
}

#[test]
fn stats_suffix_straight_line_reference_semantics() {
    // getlocal0 pushscope pushbyte 5 pop returnvoid.
    // Reference-walk semantics: getlocal0 is stack-neutral,
    // pushscope counts -1 stack / +1 scope from init_scope=1.
    let code = vec![0xd0, 0x30, 0x24, 5, 0x29, 0x47];
    let text = stats_text(&fixture_abc(code));
    assert!(text.contains("getlocal0 0:0+0,1"), "getlocal0:\n{text}");
    assert!(text.contains("pushscope 1:0-1,1"), "pushscope:\n{text}");
    assert!(text.contains("pushbyte 5 2:-1+1,2"), "pushbyte:\n{text}");
    assert!(text.contains("pop 3:0-1,2"), "pop:\n{text}");
    assert!(text.contains("returnvoid 4:-1+0,2"), "returnvoid:\n{text}");
}

#[test]
fn stats_suffix_call_argc_and_constructsuper_quirks() {
    // findpropstrict#2 callproperty#2 argc=2 constructsuper argc=1
    // deltas: +1, -2 (argc), -(1+1) = -2
    let code = vec![0x5d, 2, 0x46, 2, 2, 0x49, 1, 0x47];
    let text = stats_text(&fixture_abc(code));
    assert!(text.contains("findpropstrict"), "findpropstrict:\n{text}");
    assert!(text.contains("callproperty"), "callproperty:\n{text}");
    assert!(text.contains("constructsuper"), "constructsuper:\n{text}");
    // stack positions: findpropstrict at 0, callproperty at 1,
    // constructsuper at -1, returnvoid at -3
    assert!(text.contains(" 1:1-2,"), "callproperty suffix:\n{text}");
    assert!(text.contains(" 3:-3+0,"), "returnvoid suffix:\n{text}");
}

#[test]
fn stats_suffix_handler_seeded_stack_one() {
    // pushbyte 1; jump over handler; handler: getlocal0; returnvoid.
    // Layout: 0:pushbyte(2B) 2:jump->5 (4B) 6:pushbyte(2B)... simpler:
    // 0: pushbyte 1 | 2: jump +2 -> 6 | 4: (skip) pushnull | 5: pop |
    // 6: getlocal0 | 7: returnvoid. Exception 2..6 -> target 6.
    let mut abc = fixture_abc(vec![0x24, 1, 0x10, 2, 0, 0, 0x20, 0x29, 0xd0, 0x47]);
    abc.method_bodies[0].exceptions = vec![Exception {
        from_offset: 0,
        to_offset: 6,
        target_offset: 8,
        variable_name: idx(1),
        type_name: idx(2),
    }];
    let text = stats_text(&abc);
    // handler first insn (getlocal0 at addr 8, index 4) seeded stack=1
    assert!(text.contains("getlocal0 4:1+0,"), "handler seed:\n{text}");
}

#[test]
fn stats_suffix_dynamic_multiname_pops_name() {
    // getproperty MultinameL: need pool with a MultinameL entry.
    let mut abc = fixture_abc(vec![0x66, 3, 0x47]);
    abc.constant_pool.multinames.push(Multiname::MultinameL {
        namespace_set: idx(1),
    });
    abc.constant_pool.namespace_sets.push(vec![idx(1)]);
    let text = stats_text(&abc);
    // getproperty on MultinameL: base 0 plus dynamic-name pop -1
    assert!(text.contains("getproperty"), "getproperty:\n{text}");
    assert!(
        text.contains(" 0:0-1,"),
        "dynamic getproperty delta:\n{text}"
    );
    assert!(text.contains("returnvoid 1:-1+0,"), "successor:\n{text}");
}

#[test]
fn stats_off_by_default() {
    let text = render_avm2_unit(&fixture_abc(vec![0xd0, 0x47]), &RenderOptions::default());
    assert!(!text.contains(" 0:0"), "no suffix without stats:\n{text}");
}

fn first_lines(text: &str) -> String {
    text.lines().take(8).collect::<Vec<_>>().join("\n")
}
