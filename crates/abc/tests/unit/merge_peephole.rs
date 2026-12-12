//! Encoder peephole on the merge path (`PostLink.merge` with `optimize`):
//! the peephole-on merge is smaller than the peephole-off merge, and bodies
//! that the rules rewrite (`inclocal_i`, `pushbyte`, dropped converts) stay
//! parseable by the Ruffle AVM2 reader.
use super::emitter_helpers::{emit_src, ruffle_abc};
use abc::{MergeOptions, merge_abcs};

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

/// Java `Encoder.OP_pushbyte` quirk (measured against the SDK optimizer):
/// `Decoder` passes the operand unsigned (`readU8`, 255 for −1) while
/// `readByteAt` returns the signed byte (−1), so a repeated *negative*
/// pushbyte never folds to `dup`, but a repeated positive one does.
#[test]
fn pushbyte_repeat_fold_matches_java_unsigned_compare() {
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
    let merged_code = |src: &[u8]| {
        let merged = merge_abcs(&[&with_code(src)], &options(true)).unwrap();
        let decoded = abc::structured::decode_abc(&merged).unwrap();
        decoded.bodies[0].code.clone()
    };
    // pushbyte -1; pushbyte -1; returnvalue — no fold (255 != -1).
    assert_eq!(
        merged_code(&[0x24, 0xff, 0x24, 0xff, 0x48]),
        vec![0x24, 0xff, 0x24, 0xff, 0x48]
    );
    // pushbyte 1; pushbyte 1; returnvalue — folds to dup.
    assert_eq!(
        merged_code(&[0x24, 0x01, 0x24, 0x01, 0x48]),
        vec![0x24, 0x01, 0x2a, 0x48]
    );
}
