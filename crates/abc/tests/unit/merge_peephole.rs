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
