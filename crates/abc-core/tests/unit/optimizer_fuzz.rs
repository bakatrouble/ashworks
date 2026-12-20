//! Robustness fuzz for the optimizer pipeline (plan stage:
//! fuzz decode, CFG construction, transforms and emission;
//! require bounded failures rather than crashes or malformed
//! output).
//!
//! Deterministic xorshift mutations (fixed seed — a failure
//! reproduces from the iteration count alone) over two surfaces:
//!
//! 1. Whole-file byte flips/truncations of a valid multi-feature
//!    ABC through `optimize_reported` with every pass selected:
//!    no panic, and any *changed* output must pass `verify_abc`.
//! 2. Random IR field mutations (opcodes, operands, branch
//!    targets, exception ranges) run through each per-body pass:
//!    no panic, and every `Ok` result must satisfy `validate`.

#![expect(
    clippy::cast_possible_truncation,
    reason = "deterministic xorshift mutations deliberately reinterpret the low bits"
)]

use ash_abc_core::constant_pool::{C_PACKAGE_NS, ConstantPool, Multiname};
use ash_abc_core::optimizer::analysis::validate;
use ash_abc_core::optimizer::const_branch::simplify_const_branches;
use ash_abc_core::optimizer::const_fold::fold_constants;
use ash_abc_core::optimizer::ir::{IrMethod, TargetRef, decode_method_body};
use ash_abc_core::optimizer::passes::optimize_method_with;
use ash_abc_core::optimizer::pure_pop::remove_pure_pops;
use ash_abc_core::reader::Writer;
use ash_abc_core::verify::{ExceptionEntry, MethodBody, verify_abc};
use ash_abc_core::{OptimizeConfig, OptimizePass, PassSelection};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % (n as u64)) as usize
    }
}

fn pool() -> ConstantPool {
    ConstantPool {
        ints: vec![0, 42],
        uints: vec![0, 7],
        doubles: vec![0, f64::to_bits(1.5)],
        decimals: None,
        strings: vec![Vec::new(), b"void".to_vec(), b"x".to_vec()],
        namespaces: vec![(0, 0), (C_PACKAGE_NS, 0)],
        ns_sets: vec![Vec::new()],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 1 },
            Multiname::QName { ns: 1, name: 2 },
        ],
    }
}

/// One body exercising folds, branches, pure pops and a try/catch:
/// push20; push22; add_i; pop; pushtrue; iffalse->L; push1;
/// push2; add_i; throw; L: newcatch0; pop; returnvoid
/// (exception covers the throw tail, handler at newcatch).
fn body_code() -> Vec<u8> {
    vec![
        0x24, 20, 0x24, 22, 0xc5, 0x29, 0x26, 0x12, 0, 0, 0, 0x24, 1, 0x24, 2, 0xc5, 0x03, 0x5a, 0,
        0x29, 0x47,
    ]
}

fn file_bytes() -> Vec<u8> {
    let code = body_code();
    let mut w = Writer::new();
    w.write_u16(16);
    w.write_u16(46);
    pool().encode(&mut w);
    w.write_u30(1); // methods
    w.write_u30(0); // param count
    w.write_u30(1); // return type
    w.write_u30(0); // name
    w.write_u8(0); // flags
    w.write_u30(0); // instances
    w.write_u30(0); // classes
    w.write_u30(0); // scripts
    w.write_u30(1); // bodies
    w.write_u30(0); // method
    w.write_u30(9); // max_stack
    w.write_u30(9); // max_locals
    w.write_u30(0); // scope depth
    w.write_u30(9); // max_scope
    w.write_u30(u32::try_from(code.len()).unwrap_or(u32::MAX));
    w.write_bytes(&code);
    w.write_u30(1); // exceptions
    w.write_u30(11); // from (push1 of the tail)
    w.write_u30(17); // to (throw end)
    w.write_u30(17); // target (newcatch)
    w.write_u30(2); // type_name
    w.write_u30(0); // name
    w.write_u30(0); // traits
    w.into_inner()
}

fn all_passes() -> PassSelection {
    PassSelection::ALL
        .with(OptimizePass::ConstFold)
        .with(OptimizePass::ConstBranch)
        .with(OptimizePass::PurePop)
        .with(OptimizePass::TreeShaking)
        .with(OptimizePass::PoolCleanup)
}

#[test]
fn mutated_files_never_panic_and_changed_output_verifies() {
    let base = file_bytes();
    let cfg = OptimizeConfig::with_passes(all_passes());
    // Sanity: the unmutated file optimizes (or reports unavailable)
    // without panic — every mutation below inherits this shape.
    let (_, sanity) = cfg.optimize_reported(&base).expect("base reports");
    assert!(sanity.bodies > 0, "base fixture must reach the pipeline");
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut ran = 0usize;
    let mut applied = 0usize;
    // Offset of the method code inside the file: most flips land
    // there (whole-file flips almost always die at structured
    // decode, which is itself bounded-failure coverage but does
    // not reach the passes).
    let code = body_code();
    let code_off = base
        .windows(code.len())
        .position(|w| w == code.as_slice())
        .expect("code region locatable");
    for iter in 0..400 {
        let mut mutated = base.clone();
        match iter % 10 {
            // Truncation at a random length.
            9 => {
                let cut = rng.below(mutated.len());
                mutated.truncate(cut);
            }
            // Whole-file flips.
            8 => {
                let flips = 1 + rng.below(4);
                for _ in 0..flips {
                    let idx = rng.below(mutated.len());
                    mutated[idx] ^= rng.next() as u8;
                }
            }
            // Code-region flips (1-2 bytes).
            _ => {
                let flips = 1 + rng.below(2);
                for _ in 0..flips {
                    let idx = code_off + rng.below(code.len());
                    mutated[idx] ^= rng.next() as u8;
                }
            }
        }
        let Ok((bytes, report)) = cfg.optimize_reported(&mutated) else {
            continue; // bounded error is acceptable
        };
        if report.bodies > 0 {
            ran += 1;
        }
        if report.applied_transforms {
            applied += 1;
        }
        if report.applied_transforms || bytes != mutated {
            let verified = verify_abc(&bytes).expect("changed output must decode");
            assert!(
                verified.is_ok(),
                "iter {iter}: transformed output fails verification: {:?}",
                verified.failures
            );
        }
        // The loud plain form must agree-or-error, never panic.
        let _ = cfg.optimize(&mutated);
    }
    assert!(ran > 50, "mutations should often still decode: ran={ran}");
    assert!(applied > 0, "some mutations should still transform");
}

fn valid_ir() -> IrMethod {
    let b = MethodBody {
        method: 0,
        max_stack: 9,
        max_registers: 9,
        scope_depth: 0,
        max_scope: 9,
        code: body_code(),
        exceptions: vec![ExceptionEntry {
            from: 11,
            to: 17,
            target: 17,
            type_name: 2,
            name: 0,
        }],
    };
    decode_method_body(&pool(), 16, 1, &b).expect("seed body decodes")
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "mutation loop interleaves four pass checks over the same mutated IR"
)]
fn mutated_ir_never_panics_and_ok_results_validate() {
    let seed = valid_ir();
    let sel = all_passes();
    let mut rng = Rng(0xc2b2_ae3d_27d4_eb4f);
    let mut ok_results = 0usize;
    for iter in 0..400 {
        let mut ir = seed.clone();
        let edits = 1 + rng.below(3);
        for _ in 0..edits {
            if ir.instrs.is_empty() {
                break;
            }
            let idx = rng.below(ir.instrs.len());
            match rng.below(4) {
                0 => ir.instrs[idx].op = rng.next() as u8,
                1 => {
                    let pos = rng.below(2);
                    if ir.instrs[idx].operands.len() > pos {
                        ir.instrs[idx].operands[pos] = rng.next() as u32 % 700;
                    }
                }
                2 => {
                    let target = TargetRef::Instr((rng.next() as u32) % 40);
                    ir.instrs[idx].branch = Some(target);
                }
                _ => {
                    if let Some(e) = ir.exceptions.first_mut() {
                        let v = (rng.next() as u32) % 25;
                        e.from = ash_abc_core::optimizer::ir::CodePos::Instr(v);
                        e.to = ash_abc_core::optimizer::ir::CodePos::Instr(v + 1);
                        e.target = ash_abc_core::optimizer::ir::CodePos::Instr(v);
                    }
                }
            }
        }
        macro_rules! check {
            ($run:expr) => {
                if let Ok(out) = $run {
                    ok_results += 1;
                    assert!(
                        validate(&out.ir).is_ok(),
                        "iter {iter}: pass returned invalid IR"
                    );
                }
            };
        }
        check!(fold_constants(&pool(), &ir));
        check!(simplify_const_branches(&pool(), &ir));
        check!(remove_pure_pops(&pool(), &ir));
        if let Ok((out_ir, _)) = optimize_method_with(&pool(), &ir, sel) {
            ok_results += 1;
            assert!(
                validate(&out_ir).is_ok(),
                "iter {iter}: driver returned invalid IR"
            );
        }
    }
    assert!(
        ok_results > 100,
        "many mutations should stay valid: {ok_results}"
    );
}
