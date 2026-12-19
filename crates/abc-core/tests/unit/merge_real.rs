//! Merge gates over real framework ABCs (moved from
//! `crates/abc/src/merge/tests.rs`): merge every `library.swf` script set
//! in the binary SDK's `frameworks/libs` SWCs and check each merged blob
//! through the Ruffle AVM2 reader and our own byte-exact round-trip, with
//! script/init ordering and section counts verified. Plus the structural
//! decimal-pool merge (no real sample exists).

use super::merge_support as sup;
use abc_core::constant_pool::{ConstantPool, MINOR_WITH_DECIMAL};
use abc_core::reader::{Error, Reader};
use abc_core::{MergeOptions, UnifiedAbc, merge_abcs};

/// Outcome of merging one SWC: `None` when it carries no ABC payloads.
struct SwcStats {
    scripts: usize,
    bytes_in: usize,
    bytes_out: usize,
}

fn ruffle_counts(bytes: &[u8]) -> Result<(usize, usize, usize, Vec<u32>), String> {
    let abc = swf::avm2::read::Reader::new(bytes)
        .read()
        .map_err(|e| format!("ruffle read failed: {e:?}"))?;
    let inits = abc.scripts.iter().map(|s| s.init_method.0).collect();
    Ok((
        abc.methods.len(),
        abc.scripts.len(),
        abc.method_bodies.len(),
        inits,
    ))
}

fn merge_one_swc(
    swc: &std::path::Path,
    options: &MergeOptions,
) -> Result<Option<SwcStats>, String> {
    let payloads = sup::swc_abcs(swc)?;
    if payloads.is_empty() {
        return Ok(None);
    }
    let refs: Vec<&[u8]> = payloads.iter().map(Vec::as_slice).collect();
    let merged = merge_abcs(&refs, options).map_err(|e| format!("merge failed: {e}"))?;
    ruffle_counts(&merged).map_err(|e| format!("merged {e}"))?;
    let file = UnifiedAbc::round_trip(&merged).map_err(|e| format!("round-trip failed: {e}"))?;
    let (mut methods, mut scripts, mut bodies) = (0usize, 0usize, 0usize);
    let mut expected_inits = Vec::new();
    let mut base = 0u32;
    for p in &payloads {
        let (m, s, b, inits) = ruffle_counts(p).map_err(|e| format!("input {e}"))?;
        methods += m;
        scripts += s;
        bodies += b;
        expected_inits.extend(inits.iter().map(|i| i + base));
        base += u32::try_from(m).map_err(|e| format!("too many methods: {e}"))?;
    }
    if file.counts().methods != methods
        || file.counts().scripts != scripts
        || file.counts().bodies != bodies
    {
        return Err(format!(
            "count mismatch {:?} vs {methods}/{scripts}/{bodies}",
            file.counts()
        ));
    }
    // Script ordering: init sequence is the concatenation of per-file
    // (init + method base).
    let merged_ruffle = swf::avm2::read::Reader::new(&merged)
        .read()
        .map_err(|e| format!("{e:?}"))?;
    let actual_inits: Vec<u32> = merged_ruffle
        .scripts
        .iter()
        .map(|s| s.init_method.0)
        .collect();
    if actual_inits != expected_inits {
        return Err("script order shifted".to_string());
    }
    Ok(Some(SwcStats {
        scripts: payloads.len(),
        bytes_in: payloads.iter().map(Vec::len).sum(),
        bytes_out: merged.len(),
    }))
}

/// Exhaustive gate: merge *every* `library.swf` script set in the binary
/// SDK's `frameworks/libs` SWCs and check each merged blob.
#[expect(
    clippy::cast_precision_loss,
    reason = "test-only progress tally: SWC byte counts are MB-scale, far below 2^52"
)]
#[test]
fn real_framework_abcs_merge() {
    let flex_home = std::env::var("FLEX_HOME").unwrap_or_default();
    let libs = std::path::PathBuf::from(&flex_home).join("frameworks/libs");
    if flex_home.is_empty() || !libs.is_dir() {
        eprintln!("SKIP real_framework_abcs_merge: FLEX_HOME/frameworks/libs missing");
        return;
    }
    let mut swcs: Vec<std::path::PathBuf> = Vec::new();
    let mut stack = vec![libs];
    while let Some(dir) = stack.pop() {
        let mut entries: Vec<_> = std::fs::read_dir(&dir)
            .map_or_else(|_| Vec::new(), |rd| rd.filter_map(Result::ok).collect());
        entries.sort_by_key(std::fs::DirEntry::path);
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("swc") {
                swcs.push(path);
            }
        }
    }
    assert!(!swcs.is_empty(), "expected SWCs under frameworks/libs");
    let options = MergeOptions::default();
    let mut swcs_merged = 0usize;
    let mut scripts_merged = 0usize;
    let mut bytes_in = 0usize;
    let mut bytes_out = 0usize;
    let mut failures: Vec<String> = Vec::new();
    for swc in &swcs {
        match merge_one_swc(swc, &options) {
            Ok(Some(stats)) => {
                swcs_merged += 1;
                scripts_merged += stats.scripts;
                bytes_in += stats.bytes_in;
                bytes_out += stats.bytes_out;
            }
            Ok(None) => {}
            Err(e) => failures.push(format!("{}: {e}", swc.display())),
        }
    }
    assert!(failures.is_empty(), "merge failures: {failures:?}");
    assert!(swcs_merged > 0, "expected at least one merged SWC");
    let percent = 100.0 * bytes_out as f64 / bytes_in.max(1) as f64;
    eprintln!(
        "real_framework_abcs_merge: {swcs_merged} SWCs, {scripts_merged} scripts, {bytes_in} -> {bytes_out} bytes ({percent:.1}%)"
    );
}

/// Skip one traits block with the public reader (mirrors the `UnifiedAbc`
/// section walk; test-only).
fn skip_traits(r: &mut Reader<'_>) -> Result<(), Error> {
    let count = r.read_u30()?;
    for _ in 0..count {
        r.read_u30()?; // name
        let kind = r.read_u8()?;
        match kind & 0x0f {
            0x00 | 0x06 => {
                r.skip_entries(2)?;
                if r.read_u30()? != 0 {
                    r.skip(1)?;
                }
            }
            0x01..=0x05 => {
                r.skip_entries(2)?;
            }
            _ => return Err(Error::InvalidData("bad trait tag".to_string())),
        }
        if (kind >> 4) & sup::TRAIT_FLAG_METADATA != 0 {
            let n = r.read_u30()?;
            r.skip_entries(n)?;
        }
    }
    Ok(())
}

/// Extract per-body `(method, code)` pairs with the public reader walk
/// (Ruffle 0.4 has no decimal-pool support, so the decimal test cannot use
/// it for body bytes).
fn body_codes(bytes: &[u8]) -> Vec<(u32, Vec<u8>)> {
    let mut r = Reader::new(bytes);
    let minor = r.read_u16().unwrap();
    r.read_u16().unwrap(); // major
    let _pool = ConstantPool::decode(&mut r, minor >= MINOR_WITH_DECIMAL).unwrap();
    let methods = r.read_u30().unwrap();
    for _ in 0..methods {
        let params = r.read_u30().unwrap();
        r.skip_entries(1).unwrap(); // return type
        r.skip_entries(params).unwrap();
        r.skip_entries(1).unwrap(); // name
        let flags = r.read_u8().unwrap();
        if flags & sup::METHOD_HAS_OPTIONAL != 0 {
            let n = r.read_u30().unwrap();
            for _ in 0..n {
                r.skip_entries(1).unwrap();
                r.read_u8().unwrap(); // value kind
            }
        }
        if flags & 0x80 != 0 {
            r.skip_entries(params).unwrap();
        }
    }
    let metadata = r.read_u30().unwrap();
    for _ in 0..metadata {
        r.skip_entries(1).unwrap(); // name
        let n = r.read_u30().unwrap();
        r.skip_entries(n * 2).unwrap();
    }
    let classes = r.read_u30().unwrap();
    for _ in 0..classes {
        r.skip_entries(2).unwrap(); // name + super
        let flags = r.read_u8().unwrap();
        if flags & 0x08 != 0 {
            r.skip_entries(1).unwrap(); // protected namespace
        }
        let ifaces = r.read_u30().unwrap();
        r.skip_entries(ifaces).unwrap();
        r.skip_entries(1).unwrap(); // iinit
        skip_traits(&mut r).unwrap();
    }
    for _ in 0..classes {
        r.skip_entries(1).unwrap(); // cinit
        skip_traits(&mut r).unwrap();
    }
    let scripts = r.read_u30().unwrap();
    for _ in 0..scripts {
        r.skip_entries(1).unwrap(); // init
        skip_traits(&mut r).unwrap();
    }
    let bodies = r.read_u30().unwrap();
    let mut out = Vec::new();
    for _ in 0..bodies {
        let method = r.read_u30().unwrap();
        r.skip_entries(4).unwrap(); // max_stack, max_regs, scope_depth, max_scope
        let len = usize::try_from(r.read_u30().unwrap()).unwrap();
        let code = r.read_bytes(len).unwrap().to_vec();
        let ex = r.read_u30().unwrap();
        let fields: u32 = if minor == 15 { 4 } else { 5 };
        r.skip_entries(ex * fields).unwrap();
        skip_traits(&mut r).unwrap();
        out.push((method, code));
    }
    assert_eq!(r.remaining(), 0);
    out
}

#[test]
fn decimal_pool_merges_when_present() {
    // minor 17 with a decimal section (no real sample exists; the path is
    // structural). Decimals [d1] + [d1, d2] merge with dedup.
    fn pool_dec(decimals: &[[u8; 16]]) -> ConstantPool {
        let mut p = sup::pool(&[], &[], &[], vec![], &[]);
        p.decimals = Some({
            let mut v = vec![[0u8; 16]];
            v.extend_from_slice(decimals);
            v
        });
        p
    }
    let d1 = [1u8; 16];
    let d2 = [2u8; 16];
    // pushdecimal 1, pop, returnvoid
    let code_a = vec![0x33, 0x01, 0x29, 0x47];
    let code_b = vec![0x33, 0x01, 0x29, 0x47, 0x33, 0x02, 0x29, 0x47];
    let abc_a = sup::assemble_minor(
        17,
        &pool_dec(&[d1]),
        &[],
        &[],
        &[(0, vec![])],
        &[(0, code_a)],
    );
    let abc_b = sup::assemble_minor(
        17,
        &pool_dec(&[d1, d2]),
        &[],
        &[],
        &[(0, vec![])],
        &[(0, code_b)],
    );
    let merged = merge_abcs(&[&abc_a, &abc_b], &MergeOptions::default()).unwrap();
    let file = UnifiedAbc::round_trip(&merged).unwrap();
    assert_eq!(file.minor, 17);
    assert_eq!(
        file.pool.decimals,
        Some(vec![[0u8; 16], [1u8; 16], [2u8; 16]])
    );
    // A still pushes decimal 1; B pushes 1 then 2.
    let bodies = body_codes(&merged);
    assert_eq!(bodies.len(), 2);
    assert_eq!(&bodies[0].1[..], &[0x33, 0x01, 0x29, 0x47]);
    assert_eq!(
        &bodies[1].1[..],
        &[0x33, 0x01, 0x29, 0x47, 0x33, 0x02, 0x29, 0x47]
    );
}

/// Identity-preserving ns_set remap (linkdiff merge-order evidence):
/// a singleton packageInternal set and its dependent Multiname survive
/// the merge verbatim (dedup only on exact resolved-tuple equality,
/// never dropped, never downgraded to QName), across two files.
#[test]
fn singleton_nsset_and_multiname_survive_merge_identity() {
    use abc_core::constant_pool::{C_PACKAGE_INTERNAL_NS, Multiname};
    let build = || {
        let pool = sup::pool(
            &["", "Main_Svg"],
            &[(C_PACKAGE_INTERNAL_NS, 1)],
            &[vec![1]],
            vec![Multiname::Multiname { name: 2, ns_set: 1 }],
            &[],
        );
        sup::assemble(
            &pool,
            &[(vec![], 1, 0, 0, vec![])],
            &[],
            &[(0, vec![])],
            &[],
        )
    };
    let merged = merge_abcs(&[&build(), &build()], &MergeOptions::default()).unwrap();
    let file = UnifiedAbc::round_trip(&merged).unwrap();
    assert_eq!(
        file.pool.ns_sets.len(),
        2,
        "dummy plus the one deduped singleton set: {:?}",
        file.pool.ns_sets
    );
    assert_eq!(file.pool.ns_sets[1].len(), 1, "singleton preserved");
    assert!(
        file.pool
            .multinames
            .iter()
            .any(|mn| matches!(mn, Multiname::Multiname { ns_set: 1, .. })),
        "dependent Multiname kept its ns_set form: {:?}",
        file.pool.multinames
    );
    let _ = sup::ruffle_read(&merged);
}

/// Duplicate elements inside an ns_set survive the merge (Java remaps
/// sets verbatim; multiplicity is part of identity).
#[test]
fn nsset_duplicate_elements_survive_merge() {
    use abc_core::constant_pool::{C_PACKAGE_INTERNAL_NS, C_PROTECTED_NS, Multiname};
    let pool = sup::pool(
        &["", "x"],
        &[(C_PACKAGE_INTERNAL_NS, 1), (C_PROTECTED_NS, 2)],
        &[vec![1, 1, 2]],
        vec![Multiname::Multiname { name: 2, ns_set: 1 }],
        &[],
    );
    let abc = sup::assemble(
        &pool,
        &[(vec![], 1, 0, 0, vec![])],
        &[],
        &[(0, vec![])],
        &[],
    );
    let merged = merge_abcs(&[&abc], &MergeOptions::default()).unwrap();
    let file = UnifiedAbc::round_trip(&merged).unwrap();
    assert_eq!(
        file.pool.ns_sets[1].len(),
        3,
        "duplicates preserved, remapped"
    );
    assert_eq!(file.pool.ns_sets[1][0], file.pool.ns_sets[1][1]);
    let _ = sup::ruffle_read(&merged);
}
