//!  R4 first slice: symbolic `Instr` IR dual-run tests.
//!
//! For each leaf case: (1) old path — parse `return <leaf>;` in a
//! `:*` method, emit through the public emitter, decode with the
//! unified ABC reader; (2) IR path — lower the same leaf AST to
//! [`Instr`]s and encode into a clone of the decoded pool. Asserts
//! byte identity (old body = prologue + IR bytes + `returnvalue`)
//! and symbolic-op identity through the swf reader (the doc's
//! "semantic equality via unified ABC decode"). Display dumps are
//! pinned by golden fixtures under `fixtures/instr_ir/` (bless
//! with `INSTR_IR_BLESS=1`).

use ash_abc_core::UnifiedAbc;
use ash_abc_core::constant_pool::ConstantPool;
use ash_abc_emit::instr_ir::{Instr, LabelId, dump, encode, encode_fragment, lower_leaf};
use ash_asc_parser::ast as A;
use ash_asc_parser::lexer::Span;
use std::path::PathBuf;

/// Dual-run cases: (fixture name, `return` source snippet, leaf AST).
fn cases() -> Vec<(&'static str, &'static str, A::ExprKind)> {
    use A::ExprKind::{Bool, Null, Number, Str, This};
    vec![
        ("null", "null", Null),
        ("true", "true", Bool(true)),
        ("false", "false", Bool(false)),
        ("this", "this", This),
        ("int_byte", "5", Number("5".into())),
        ("int_short", "300", Number("300".into())),
        ("int_pool", "100000", Number("100000".into())),
        ("int_max", "2147483647", Number("2147483647".into())),
        ("uint_max", "4294967295", Number("4294967295".into())),
        ("uint_forced", "5u", Number("5u".into())),
        (
            "int_forced_wrap",
            "4294967295i",
            Number("4294967295i".into()),
        ),
        ("hex_int", "0x10", Number("0x10".into())),
        ("hex_uint", "0xFFFFFFFF", Number("0xFFFFFFFF".into())),
        ("double_frac", "1.5", Number("1.5".into())),
        ("double_integral", "5.0", Number("5.0".into())),
        ("double_zero", "0.0", Number("0.0".into())),
        ("double_exp", "1e3", Number("1e3".into())),
        ("decimal_m", "1.5m", Number("1.5m".into())),
        ("string_plain", "\"hello\"", Str("hello".into())),
        ("string_empty", "\"\"", Str(String::new())),
        (
            "string_escapes",
            "\"a\\\"b\\n\\u00e7\"",
            Str("a\"b\n\u{00e7}".into()),
        ),
    ]
}

pub(crate) fn expr(kind: A::ExprKind) -> A::Expr {
    A::Expr {
        id: A::UNNUMBERED_NODE,
        kind,
        span: Span::default(),
    }
}

/// Old path: emit `return <src>;` in `Main.f`, decode, return the
/// cloned pool and `Main/f` body code.
pub(crate) fn old_body(src: &str) -> (ConstantPool, Vec<u8>) {
    let source =
        format!("package {{ public class Main {{ public function f():* {{ return {src}; }} }} }}");
    let prog = ash_asc_parser::parser::parse(&source).expect("fixture must parse");
    let mut em = ash_abc_emit::Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    let abc = UnifiedAbc::decode(&bytes).expect("unified decode");
    UnifiedAbc::round_trip(&bytes).expect("round trip");
    let pool = abc.pool.clone();
    let midx = abc
        .methods
        .iter()
        .position(|m| {
            pool.strings
                .get(m.name.get())
                .is_some_and(|s| s.as_slice() == b"Main/f")
        })
        .expect("method Main/f");
    let body = abc
        .bodies
        .iter()
        .find(|b| b.method.get() == midx)
        .expect("body Main/f");
    (pool, body.code.clone())
}

/// Symbolic op strings for a code fragment, resolving pool indices
/// against `pool`. The vendored swf reader has no decimal op, so
/// this decodes the exact leaf opcode set by hand (test-only
/// decoder; byte identity above is the stronger assert).
#[expect(
    clippy::cast_possible_wrap,
    reason = "test decoder: wrapped pushshort/pushbyte values reinterpret by construction"
)]
fn symbolic_ops(code: &[u8], pool: &ConstantPool) -> Vec<String> {
    fn u30(code: &[u8], pos: &mut usize) -> u32 {
        let mut v: u32 = 0;
        let mut shift = 0;
        loop {
            let b = code[*pos];
            *pos += 1;
            v |= u32::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                return v;
            }
            shift += 7;
        }
    }
    let mut ops = Vec::new();
    let mut pos = 0usize;
    while pos < code.len() {
        let op = code[pos];
        pos += 1;
        ops.push(match op {
            0x09 => "label".into(),
            0x10 => {
                let v = i32::from(code[pos])
                    | i32::from(code[pos + 1]) << 8
                    | i32::from(code[pos + 2]) << 16;
                pos += 3;
                let off = (v << 8) >> 8;
                format!("jump {off}")
            }
            0x20 => "pushnull".into(),
            0x21 => "pushundefined".into(),
            0x24 => {
                let v = code[pos] as i8;
                pos += 1;
                format!("pushbyte {v}")
            }
            0x25 => format!("pushshort {}", u30(code, &mut pos) as i32),
            0x26 => "pushtrue".into(),
            0x27 => "pushfalse".into(),
            0x28 => "pushnan".into(),
            0x2c => {
                let i = u30(code, &mut pos) as usize;
                let s = String::from_utf8_lossy(&pool.strings[i]).into_owned();
                format!("pushstring {s:?}")
            }
            0x2d => format!("pushint {}", pool.ints[u30(code, &mut pos) as usize]),
            0x2e => format!("pushuint {}", pool.uints[u30(code, &mut pos) as usize]),
            0x2f => format!(
                "pushdouble {}",
                f64::from_bits(pool.doubles[u30(code, &mut pos) as usize])
            ),
            0x33 => {
                use std::fmt::Write as _;
                let i = u30(code, &mut pos) as usize;
                let d = pool.decimals.as_ref().expect("decimal pool")[i];
                let mut hex = String::new();
                for b in &d {
                    let _ = write!(hex, "{b:02x}");
                }
                format!("pushdecimal {hex}")
            }
            0x30 => "pushscope".into(),
            0x48 => "returnvalue".into(),
            0x62 => format!("getlocal {}", u30(code, &mut pos)),
            0xd0..=0xd3 => format!("getlocal {}", op - 0xd0),
            other => panic!("test decoder: unexpected opcode {other:#04x}"),
        });
    }
    ops
}

#[test]
fn dual_run_leaf_cases_byte_and_symbolic() {
    for (name, src, kind) in cases() {
        let (pool, old_code) = old_body(src);
        let instrs =
            lower_leaf(&expr(kind)).unwrap_or_else(|e| panic!("{name}: lower failed: {e}"));
        let mut pool2 = pool.clone();
        let ir_code =
            encode(&instrs, &mut pool2).unwrap_or_else(|e| panic!("{name}: encode failed: {e}"));
        // Byte identity: old body = getlocal0;pushscope + IR + returnvalue.
        let mut expect = vec![0xd0u8, 0x30];
        expect.extend_from_slice(&ir_code);
        expect.push(0x48);
        assert_eq!(old_code, expect, "{name}: byte divergence");
        // Semantic identity through decode (prologue/return stripped).
        let old_ops = symbolic_ops(&old_code, &pool);
        let ir_ops = symbolic_ops(&ir_code, &pool2);
        let stripped: &[String] = &old_ops[2..old_ops.len() - 1];
        assert_eq!(stripped, ir_ops.as_slice(), "{name}: symbolic divergence");
        // Encoding must not have needed new pool entries: every leaf
        // operand already existed in the old pool (dedup hit), so the
        // cloned pool is unchanged. (Decimal section: old pool has
        // `Some` only when the leaf interned one — matched above.)
        assert_eq!(pool, pool2, "{name}: pool grew during IR encode");
    }
}

#[test]
fn lower_declines_non_leaf() {
    let e = expr(A::ExprKind::Array(vec![]));
    let err = lower_leaf(&e).expect_err("array must decline");
    assert!(
        matches!(
            err,
            ash_abc_emit::EmitError::UnsupportedInstrLeaf { kind: "array", .. }
        ),
        "unexpected error: {err:?}"
    );
}

#[test]
fn lower_box_error_super() {
    let boxed = expr(A::ExprKind::Box(Box::new(expr(A::ExprKind::Null))));
    assert_eq!(lower_leaf(&boxed).expect("box"), vec![Instr::PushNull]);
    let err_node = expr(A::ExprKind::Error("boom".into()));
    assert_eq!(
        lower_leaf(&err_node).expect("error"),
        vec![Instr::PushUndefined]
    );
    let sup = expr(A::ExprKind::Super);
    assert_eq!(lower_leaf(&sup).expect("super"), vec![Instr::GetLocal(0)]);
}

#[test]
fn encode_label_jump_patch() {
    let id = LabelId(1);
    let instrs = vec![
        Instr::Jump(id),
        Instr::PushInt(1),
        Instr::Label(id),
        Instr::PushNull,
    ];
    let (bytes, _pool) = encode_fragment(&instrs).expect("fragment");
    // jump +2 (field ends at 4, target at 6), pushbyte 1, pushnull.
    assert_eq!(bytes, vec![0x10, 0x02, 0x00, 0x00, 0x24, 0x01, 0x20]);
    assert_eq!(dump(&instrs), "jump L1\npushint 1\nL1:\npushnull");
}

#[test]
fn encode_label_errors() {
    let id = LabelId(7);
    let dup = vec![Instr::Label(id), Instr::Label(id)];
    assert!(matches!(
        encode_fragment(&dup),
        Err(ash_abc_emit::EmitError::DuplicateInstrLabel { label: 7 })
    ));
    let unbound = vec![Instr::Jump(id)];
    assert!(matches!(
        encode_fragment(&unbound),
        Err(ash_abc_emit::EmitError::UnboundLabel { label: 7 })
    ));
}

#[test]
fn encode_getlocal_and_negative_ladder() {
    let (b4, _) = encode_fragment(&[Instr::GetLocal(4)]).expect("getlocal4");
    assert_eq!(b4, vec![0x62, 0x04]);
    let (b3, _) = encode_fragment(&[Instr::GetLocal(3)]).expect("getlocal3");
    assert_eq!(b3, vec![0xd3]);
    let (neg, pool) = encode_fragment(&[Instr::PushInt(-300)]).expect("neg300");
    let ops = symbolic_ops(&neg, &pool);
    assert_eq!(ops, vec!["pushshort -300".to_string()]);
    let (nan, _pool) = encode_fragment(&[
        Instr::PushNan,
        Instr::PushBool(true),
        Instr::PushBool(false),
    ])
    .expect("nan/bools");
    assert_eq!(nan, vec![0x28, 0x26, 0x27]);
    assert_eq!(
        dump(&[
            Instr::PushNan,
            Instr::PushBool(true),
            Instr::PushBool(false)
        ]),
        "pushnan\npushtrue\npushfalse"
    );
}

pub(crate) fn manifest_dir() -> PathBuf {
    if let Ok(v) = std::env::var("CARGO_MANIFEST_DIR") {
        return PathBuf::from(v);
    }
    let mut dir = std::env::current_dir().expect("cwd");
    loop {
        if dir.join("crates/abc-emit/Cargo.toml").exists() {
            return dir.join("crates/abc-emit");
        }
        assert!(
            dir.pop(),
            "no CARGO_MANIFEST_DIR and no workspace root from cwd"
        );
    }
}

#[test]
fn instr_display_goldens() {
    let dir = manifest_dir().join("tests/unit/fixtures/instr_ir");
    let bless = std::env::var_os("INSTR_IR_BLESS").is_some();
    if bless {
        std::fs::create_dir_all(&dir).expect("fixture dir");
    }
    for (name, _src, kind) in cases() {
        let instrs =
            lower_leaf(&expr(kind)).unwrap_or_else(|e| panic!("{name}: lower failed: {e}"));
        let text = dump(&instrs);
        let path = dir.join(format!("{name}.txt"));
        if bless {
            std::fs::write(&path, format!("{text}\n")).expect("write fixture");
        } else {
            let golden = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("missing fixture {}: {e}", path.display()));
            assert_eq!(golden.trim_end(), text, "{name}: display golden");
        }
    }
}
