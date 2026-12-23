//! Encoder peephole on the merge path (`PostLink.merge` with `optimize`):
//! the peephole-on merge is smaller than the peephole-off merge, and bodies
//! that the rules rewrite (`inclocal_i`, `pushbyte`, dropped converts) stay
//! parseable by the Ruffle AVM2 reader.
use super::emitter_fixtures::{emit_src, ruffle_abc};
use ash_abc_core::{MergeOptions, merge_abcs};

fn options(peephole: bool) -> MergeOptions {
    MergeOptions {
        peephole,
        ..MergeOptions::default()
    }
}

/// Small int constants (`pushshort` in the emitter, `pushbyte` after the
/// peephole), a `setlocal` after `increment_i` (→ `inclocal_i`), and a
/// `subtract 1` (→ `decrement_i`).
const SRC: &str = "package { public class PeepA { \
    public function f():int { \
        var a:int = 5; \
        var b:int = a + 3; \
        b++; \
        b = b - 1; \
        return b; \
    } } }";

#[test]
fn peephole_merge_is_smaller_and_parses() {
    let (abc, _) = emit_src(SRC);
    let on = merge_abcs(&[&abc], &options(true)).unwrap();
    let off = merge_abcs(&[&abc], &options(false)).unwrap();
    assert!(
        on.len() < off.len(),
        "peephole on ({}) must be smaller than off ({})",
        on.len(),
        off.len()
    );
    ruffle_abc(&on);
    ruffle_abc(&off);
}

#[test]
fn peephole_merge_loop_increments_parse() {
    const LOOP: &str = "package { public class PeepB { \
        public function g():int { \
            var i:int = 0; \
            var s:int = 0; \
            while (i < 10) { s = s + i; i++; } \
            i--; \
            return s; \
        } } }";
    let (abc, _) = emit_src(LOOP);
    let on = merge_abcs(&[&abc], &options(true)).unwrap();
    ruffle_abc(&on);
}

/// Peephole repeat-fold rule for `pushbyte`: the encoder compares
/// the unsigned operand byte against the signed value, so a repeated
/// *negative* pushbyte never folds to `dup`, but a repeated positive
/// one does. Asserted at opcode level (dup presence / pushbyte
/// count), not as exact merged bytes.
#[test]
fn pushbyte_repeat_fold_keeps_negative_unfolded() {
    use super::merge_support as sup;
    fn with_code(code: &[u8]) -> Vec<u8> {
        let pool = sup::pool(&["x"], &[], &[], vec![], &[]);
        sup::assemble(
            &pool,
            &[(vec![], 0, 0, 0, vec![])],
            &[],
            &[(0, vec![])],
            &[(0, code.to_vec())],
        )
    }
    fn count_op(code: &[u8], op: u8) -> usize {
        let mut n = 0;
        for b in code {
            if *b == op {
                n += 1;
            }
        }
        n
    }
    let merged_code = |src: &[u8]| {
        let merged = merge_abcs(&[&with_code(src)], &options(true)).unwrap();
        let decoded = ash_abc_core::structured::decode_abc(&merged).unwrap();
        decoded.bodies[0].code.clone()
    };
    // pushbyte -1; pushbyte -1; returnvalue — no fold (255 != -1):
    // both pushbyte instructions survive and no dup appears.
    let neg = merged_code(&[0x24, 0xff, 0x24, 0xff, 0x48]);
    assert!(
        !neg.contains(&0x2a),
        "repeated pushbyte -1 must not fold to dup: {neg:02x?}"
    );
    assert_eq!(
        count_op(&neg, 0x24),
        2,
        "both pushbyte -1 survive: {neg:02x?}"
    );
    // pushbyte 1; pushbyte 1; returnvalue — folds to dup: one
    // pushbyte remains, followed by dup.
    let pos = merged_code(&[0x24, 0x01, 0x24, 0x01, 0x48]);
    assert!(
        pos.contains(&0x2a),
        "repeated pushbyte 1 folds to dup: {pos:02x?}"
    );
    assert_eq!(
        count_op(&pos, 0x24),
        1,
        "positive repeat collapses to one pushbyte: {pos:02x?}"
    );
}

/// Statement-position method calls: the emitter emits
/// `callproperty; pop` (any return type); only the Encoder peephole
/// (`PostLink.merge` under `-compiler.optimize`) collapses that to
/// `callpropvoid`. With the peephole off the pair survives verbatim.
#[test]
fn statement_call_pop_folds_to_callpropvoid_only_when_peephole_on() {
    const CALL: &str = "package { public class PeepC { \
        public function gv():void {} \
        public function f():void { gv(); } } }";
    fn op_names(bytes: &[u8]) -> Vec<String> {
        let file = ruffle_abc(bytes);
        let mut names = Vec::new();
        for body in &file.method_bodies {
            let mut r = swf::avm2::read::Reader::new(&body.code);
            while let Ok(insn) = r.read_op() {
                names.push(format!("{insn:?}"));
            }
        }
        names
    }
    let (abc, _) = emit_src(CALL);
    let off = merge_abcs(&[&abc], &options(false)).unwrap();
    let off_ops = op_names(&off);
    assert!(
        off_ops.iter().any(|o| o.starts_with("CallProperty")),
        "peephole off keeps callproperty: {off_ops:?}"
    );
    assert!(
        off_ops
            .windows(2)
            .any(|w| w[0].starts_with("CallProperty") && w[1] == "Pop"),
        "peephole off keeps the pop after the statement call: {off_ops:?}"
    );
    assert!(
        !off_ops.iter().any(|o| o.starts_with("CallPropVoid")),
        "peephole off must not emit callpropvoid: {off_ops:?}"
    );
    let on = merge_abcs(&[&abc], &options(true)).unwrap();
    let on_ops = op_names(&on);
    assert!(
        on_ops.iter().any(|o| o.starts_with("CallPropVoid")),
        "peephole on folds to callpropvoid: {on_ops:?}"
    );
    assert!(
        !on_ops.iter().any(|o| o.starts_with("CallProperty")),
        "peephole on leaves no callproperty statement call: {on_ops:?}"
    );
}
