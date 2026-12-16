//! Slice-15 parallel merge remap: `merge_abcs` with
//! `jobs > 1` precomputes method-body remaps concurrently
//! and must produce byte-identical output to the serial
//! merge (peephole on and off), including loop-heavy
//! bodies that exercise branch fixups.

use super::emitter_helpers::emit_src;
use abc::{MergeOptions, merge_abcs};

fn srcs() -> Vec<String> {
    (0..8)
        .map(|i| {
            format!(
                "package {{ public class Par{i} {{ \
                 public function f():int {{ \
                     var a:int = {i}; var b:int = a + 3; b++; b = b - 1; \
                     var s:int = 0; var k:int = 0; \
                     while (k < 10) {{ s = s + k; k++; }} \
                     return b + s; \
                 }} }} }}"
            )
        })
        .collect()
}

#[test]
fn merge_jobs_parallel_matches_serial() {
    let inputs: Vec<Vec<u8>> = srcs().iter().map(|s| emit_src(s).0).collect();
    let refs: Vec<&[u8]> = inputs.iter().map(Vec::as_slice).collect();
    for peephole in [true, false] {
        let serial_opts = MergeOptions {
            peephole,
            jobs: 1,
            ..MergeOptions::default()
        };
        let parallel_opts = MergeOptions {
            peephole,
            jobs: 8,
            ..MergeOptions::default()
        };
        let serial = merge_abcs(&refs, &serial_opts).expect("serial merge");
        let parallel = merge_abcs(&refs, &parallel_opts).expect("parallel merge");
        assert_eq!(
            serial, parallel,
            "parallel remap must be byte-identical (peephole={peephole})"
        );
    }
}
