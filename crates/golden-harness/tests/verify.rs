//! ABC verification helpers: fast unit checks (always run) plus the
//! opt-in blessed-corpus sweep (`VERIFY_ABC=1`): every
//! `tests/blessed/cases/<name>/output.swf` (reference output) is
//! verified unit by unit; failures not allow-listed in
//! `tests/fabricated/verify-allowlist.tsv` fail the test.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use golden_harness::verify::{Failure, parse_allowlist, unlisted, verify_swf};

fn abc_bytes(code: &[u8]) -> Vec<u8> {
    use abc::constant_pool::{ConstantPool, Multiname};
    use abc::reader::Writer;
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![Vec::new()],
        namespaces: vec![(0, 0)],
        ns_sets: vec![Vec::new()],
        multinames: vec![Multiname::QName { ns: 0, name: 0 }],
    };
    let mut w = Writer::new();
    w.write_u16(16);
    w.write_u16(46);
    pool.encode(&mut w);
    w.write_u30(1); // methods
    w.write_u30(0); // param count
    w.write_u30(0); // return type (undeclared)
    w.write_u30(0); // name
    w.write_u8(0); // flags
    w.write_u30(0); // metadata
    w.write_u30(0); // classes
    w.write_u30(0); // scripts
    w.write_u30(1); // bodies
    w.write_u30(0); // method
    w.write_u30(1); // max_stack
    w.write_u30(1); // max_registers
    w.write_u30(0); // scope depth
    w.write_u30(0); // max scope
    w.write_u30(u32::try_from(code.len()).unwrap_or(u32::MAX));
    w.write_bytes(code);
    w.write_u30(0); // exceptions
    w.write_u30(0); // traits
    w.into_inner()
}

fn swf_with_abc(code: &[u8]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&0u32.to_le_bytes()); // DoAbc2 flags
    payload.extend_from_slice(b"frame1\0");
    payload.extend_from_slice(&abc_bytes(code));
    let mut out = Vec::new();
    out.extend_from_slice(b"FWS");
    out.push(10);
    out.extend_from_slice(&0u32.to_le_bytes()); // patched below
    out.push(0); // RECT (nbits = 0)
    out.extend_from_slice(&0u16.to_le_bytes()); // frame rate
    out.extend_from_slice(&0u16.to_le_bytes()); // frame count
    if payload.len() < 63 {
        let len16 = u16::try_from(payload.len()).unwrap_or(u16::MAX);
        let hdr = (72u16 << 6) | len16;
        out.extend_from_slice(&hdr.to_le_bytes());
    } else {
        out.extend_from_slice(&(72u16 << 6 | 0x3f).to_le_bytes());
        out.extend_from_slice(
            &u32::try_from(payload.len())
                .unwrap_or(u32::MAX)
                .to_le_bytes(),
        );
    }
    out.extend_from_slice(&payload);
    out.extend_from_slice(&0u16.to_le_bytes()); // End tag
    let total = u32::try_from(out.len()).unwrap_or(u32::MAX);
    out[4..8].copy_from_slice(&total.to_le_bytes());
    out
}

#[test]
fn verify_helper_good_and_bad_bodies() {
    // pushnull; returnvoid — clean.
    let ok = verify_swf("port", "case-good", &swf_with_abc(&[0x20, 0x47]));
    assert_eq!(ok.units, 1);
    assert_eq!(ok.bodies, 1);
    assert!(ok.failures.is_empty(), "{:?}", ok.failures);

    // pop with empty stack — StackUnderflow at body 0.
    let bad = verify_swf("port", "case-bad", &swf_with_abc(&[0x29, 0x47]));
    assert_eq!(bad.units, 1);
    assert_eq!(bad.failures.len(), 1);
    let f = &bad.failures[0];
    assert_eq!(f.scope, "port");
    assert_eq!(f.case, "case-bad");
    assert_eq!(f.unit, "frame1");
    assert_eq!(f.body, Some(0));
    assert_eq!(f.kind, "StackUnderflow");
    assert!(f.message.contains("underflow"), "{}", f.message);
}

#[test]
fn verify_helper_garbage_is_decode_failure() {
    // Truncated FWS header: SWF signature present, body undecodable.
    let got = verify_swf("port", "case-junk", b"FWS");
    assert_eq!(got.units, 1);
    assert_eq!(got.failures.len(), 1);
    assert_eq!(got.failures[0].kind, "Decode");
    assert_eq!(got.failures[0].body, None);
    // Empty / non-SWF outputs (failed compiles) are not failures.
    let none = verify_swf("port", "case-empty", b"");
    assert_eq!(none.units, 0);
    assert!(none.failures.is_empty());
    let junk = verify_swf("port", "case-junk2", b"not a swf at all");
    assert_eq!(junk.units, 0);
    assert!(junk.failures.is_empty());
}

#[test]
fn allowlist_parse_and_match() {
    let text = "# comment\nscope\tcase\tunit\tbody\tkind\treason\n\
                blessed\tc1\tframe2\t7\tStackOverflow\tasc drift\n\
                port\tc2\tframe1\t-\tDecode\tbroken\n";
    let entries = parse_allowlist(text);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].body, Some(7));
    assert_eq!(entries[1].body, None);

    let failures = vec![
        Failure {
            scope: "blessed".to_string(),
            case: "c1".to_string(),
            unit: "frame2".to_string(),
            body: Some(7),
            kind: "StackOverflow",
            message: "x".to_string(),
        },
        Failure {
            scope: "port".to_string(),
            case: "c3".to_string(),
            unit: "frame1".to_string(),
            body: Some(0),
            kind: "StackUnderflow",
            message: "y".to_string(),
        },
    ];
    let bad = unlisted(&failures, &entries);
    assert_eq!(bad.len(), 1);
    assert_eq!(bad[0].case, "c3");
    let stale = golden_harness::verify::stale(&entries, &failures);
    assert_eq!(stale.len(), 1);
    assert_eq!(stale[0].case, "c2");

    // Wildcard rows (frame2 tolerance shape) match any case/body.
    let wild = parse_allowlist("port\t*\tframe2\t*\tStackOverflow\treference drift\n");
    let fw = vec![Failure {
        scope: "port".to_string(),
        case: "anything".to_string(),
        unit: "frame2".to_string(),
        body: Some(999),
        kind: "StackOverflow",
        message: "x".to_string(),
    }];
    assert!(unlisted(&fw, &wild).is_empty());
    assert!(golden_harness::verify::stale(&wild, &fw).is_empty());
}

fn allowlist_path() -> PathBuf {
    golden_harness::corpus::workspace_root()
        .join("tests")
        .join("fabricated")
        .join("verify-allowlist.tsv")
}

/// Opt-in blessed sweep: verify every reference `output.swf`.
/// Skipped unless `VERIFY_ABC=1` (keeps normal harness runtime flat).
#[test]
fn blessed_corpus_verify() {
    if std::env::var("VERIFY_ABC").as_deref() != Ok("1") {
        return;
    }
    let cases = golden_harness::corpus::corpus();
    let names: Vec<String> = cases.iter().map(|c| c.name.to_string()).collect();
    let jobs = 8usize;
    let mut results: Vec<(String, golden_harness::verify::SwfVerify)> = Vec::new();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for worker in 0..jobs {
            let mine: Vec<String> = names
                .iter()
                .enumerate()
                .filter(|(idx, _)| idx % jobs == worker)
                .map(|(_, n)| n.clone())
                .collect();
            handles.push(scope.spawn(move || {
                let mut local = Vec::new();
                for name in &mine {
                    let path = golden_harness::corpus::case_dir(name).join("output.swf");
                    if let Ok(bytes) = std::fs::read(&path) {
                        local.push((name.clone(), verify_swf("blessed", name, &bytes)));
                    }
                }
                local
            }));
        }
        for handle in handles {
            results.extend(handle.join().expect("verify worker panicked"));
        }
    });
    results.sort_by(|a, b| a.0.cmp(&b.0));

    let mut units = 0usize;
    let mut bodies = 0usize;
    let mut failures: Vec<Failure> = Vec::new();
    let mut by_kind: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, r) in &results {
        units += r.units;
        bodies += r.bodies;
        for f in &r.failures {
            *by_kind.entry(f.kind).or_insert(0) += 1;
            failures.push(f.clone());
        }
    }
    let allow_text = std::fs::read_to_string(allowlist_path()).unwrap_or_default();
    let entries = parse_allowlist(&allow_text);
    let bad = unlisted(&failures, &entries);
    println!(
        "verify[blessed]: {} cases with SWF, {} units, {} bodies, {} failures {:?}",
        results.len(),
        units,
        bodies,
        failures.len(),
        by_kind
    );
    for f in &bad {
        println!(
            "verify[blessed] FAIL {}!{} body {:?} {}: {}",
            f.case, f.unit, f.body, f.kind, f.message
        );
    }
    assert!(
        bad.is_empty(),
        "VERIFY_ABC=1: {} unlisted blessed failures ({} allow-listed)",
        bad.len(),
        failures.len() - bad.len()
    );
}
