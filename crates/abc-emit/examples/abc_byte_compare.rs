//! Byte-level ABC comparison: ours vs reference SWF `DoAbc2` payloads.
//!
//! Run with:
//! `cargo run -p abc-emit --example abc_byte_compare -- <ours.swf> <ref.swf>`
//!
//! For every `DoAbc2` tag (matched by index) it prints lengths,
//! byte-identity, and — when both sides decode — a classified diff:
//! pool section sizes, string-pool head order, section counts, and the
//! first differing byte offset. Exit code is 0 when every compared pair
//! is byte-identical, 1 otherwise (also 1 when tag counts differ).
//!
//! Whole-corpus mode:
//! `cargo run -p abc-emit --example abc_byte_compare -- --corpus <cases-dir> [--scratch <dir>]`
//! runs the port emitter against the reference `-optimize=false` output
//! for every valid `as3` fabricated case and reports the byte-identical
//! count.

use std::path::PathBuf;

fn load_abcs(path: &PathBuf) -> Vec<(String, Vec<u8>)> {
    // A directory of raw `.abc` files (one per unit) compares as the full set.
    if path.is_dir() {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(path)
            .unwrap_or_else(|e| {
                eprintln!("cannot read dir {}: {e}", path.display());
                std::process::exit(2);
            })
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("abc"))
            .collect();
        entries.sort();
        if entries.is_empty() {
            eprintln!("no .abc files in {}", path.display());
            std::process::exit(2);
        }
        return entries
            .iter()
            .map(|p| {
                (
                    p.file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    std::fs::read(p).unwrap_or_else(|e| {
                        eprintln!("cannot read {}: {e}", p.display());
                        std::process::exit(2);
                    }),
                )
            })
            .collect();
    }
    let bytes = std::fs::read(path).unwrap_or_else(|e| {
        eprintln!("cannot read {}: {e}", path.display());
        std::process::exit(2);
    });
    // Raw ABC files (from `abc_emit_file`) compare as a single unnamed payload.
    if !(bytes.starts_with(b"CWS") || bytes.starts_with(b"FWS") || bytes.starts_with(b"ZWS")) {
        return vec![(String::from("(raw abc)"), bytes)];
    }
    let movie = swf::decompress_swf(&bytes[..]).unwrap_or_else(|e| {
        eprintln!("cannot decompress {}: {e:?}", path.display());
        std::process::exit(2);
    });
    let movie = swf::parse_swf(&movie).unwrap_or_else(|e| {
        eprintln!("cannot parse {}: {e:?}", path.display());
        std::process::exit(2);
    });
    movie
        .tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::DoAbc2(b) => {
                let enc = swf::SwfStr::encoding_for_version(movie.header.version());
                Some((b.name.to_string_lossy(enc), b.data.to_vec()))
            }
            _ => None,
        })
        .collect()
}

#[path = "shared/byte_compare_dump.rs"]
mod byte_compare_dump;

#[path = "shared/corpus_compare.rs"]
mod corpus_compare;

#[path = "shared/corpus_stage.rs"]
mod corpus_stage;

use byte_compare_dump::{
    body_summary, mn_list, ns_list, nsset_list, pool_summary, ruffle_summary, string_head,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--corpus") {
        if args.len() < 3 {
            eprintln!(
                "usage: abc_byte_compare --corpus <cases-dir> [--scratch <dir>] [--filter ids] [--merged]"
            );
            std::process::exit(2);
        }
        let cases_dir = PathBuf::from(&args[2]);
        let mut scratch = std::env::temp_dir().join("opencode/abc-corpus");
        let mut filter: Option<String> = None;
        let mut merged = false;
        let mut i = 3;
        while i < args.len() {
            if args[i] == "--scratch" && i + 1 < args.len() {
                scratch = PathBuf::from(&args[i + 1]);
                i += 1;
            } else if args[i] == "--filter" && i + 1 < args.len() {
                filter = Some(args[i + 1].clone());
                i += 1;
            } else if args[i] == "--merged" {
                merged = true;
            }
            i += 1;
        }
        match corpus_compare::run_corpus(&cases_dir, &scratch, filter.as_deref(), merged) {
            Ok(_) => {}
            Err(e) => {
                eprintln!("corpus run failed: {e}");
                std::process::exit(2);
            }
        }
        return;
    }
    if args.len() != 3 {
        eprintln!("usage: abc_byte_compare <ours.swf> <ref.swf>");
        std::process::exit(2);
    }
    run_pair_mode(&args[1], &args[2]);
}

/// Pairwise tag comparison mode: aligns `DoAbc2` payloads by tag name and
/// reports per-unit byte identity.
fn run_pair_mode(ours_path: &str, ref_path: &str) {
    let ours = load_abcs(&PathBuf::from(ours_path));
    let refs = load_abcs(&PathBuf::from(ref_path));
    println!("DoAbc2 tags: ours={} ref={}", ours.len(), refs.len());
    let mut identical = 0usize;
    let mut compared = 0usize;
    // Align by tag name when both sides have several units (the
    // `-optimize=false` reference keeps one `DoAbc2` per unit, named after
    // its class; the default-optimize reference merges into `frame1`).
    let mut used = vec![false; refs.len()];
    // Align by tag name when both sides have several units (the
    // `-optimize=false` reference keeps one `DoAbc2` per unit, named after
    // its class; the default-optimize reference merges into `frame1`).
    let pairs: Vec<(usize, usize)> = if ours.len() == refs.len() {
        used.fill(true);
        (0..ours.len()).zip(0..refs.len()).collect()
    } else {
        let mut pairs = Vec::new();
        for (i, (oname, _)) in ours.iter().enumerate() {
            if let Some(j) = refs.iter().position(|(r, _)| r == oname) {
                used[j] = true;
                pairs.push((i, j));
            } else {
                // Fall back to positional pairing for the unmatched.
                if let Some(j) = used.iter().position(|u| !u) {
                    used[j] = true;
                    pairs.push((i, j));
                }
            }
        }
        pairs
    };
    for (i, j) in pairs {
        let (oname, obytes) = &ours[i];
        let (rname, rbytes) = &refs[j];
        compared += 1;
        if compare_pair(oname, obytes, rname, rbytes, i, j) {
            identical += 1;
        }
    }
    if ours.len() != refs.len() {
        println!("TAG COUNT DIFFERS: ours={} ref={}", ours.len(), refs.len());
    }
    for (j, (rname, rbytes)) in refs.iter().enumerate() {
        if !used[j] {
            println!("    ref-only tag {rname:?} len={}", rbytes.len());
        }
    }
    println!("byte-identical ABCs: {identical}/{compared}");
    if identical != compared || ours.len() != refs.len() {
        std::process::exit(1);
    }
}

/// One compared tag pair: prints lengths, byte-identity and a classified
/// diff. Returns true when the pair is byte-identical.
fn compare_pair(
    oname: &str,
    obytes: &[u8],
    rname: &str,
    rbytes: &[u8],
    i: usize,
    j: usize,
) -> bool {
    let same = obytes == rbytes;
    println!(
        "[ours{i}/ref{j}] name ours={oname:?} ref={rname:?} len ours={} ref={} {}",
        obytes.len(),
        rbytes.len(),
        if same { "IDENTICAL" } else { "DIFFER" },
    );
    if same {
        return true;
    }
    let first = obytes
        .iter()
        .zip(rbytes.iter())
        .position(|(a, b)| a != b)
        .unwrap_or(obytes.len().min(rbytes.len()));
    println!("    first-diff byte offset={first}");
    match (
        abc_core::AbcFile::decode(obytes),
        abc_core::AbcFile::decode(rbytes),
    ) {
        (Ok(o), Ok(r)) => {
            let oc = &o.counts;
            let rc = &r.counts;
            println!(
                "    sections ours methods={} metadata={} classes={} scripts={} bodies={}",
                oc.methods, oc.metadata, oc.classes, oc.scripts, oc.bodies
            );
            println!(
                "    sections ref  methods={} metadata={} classes={} scripts={} bodies={}",
                rc.methods, rc.metadata, rc.classes, rc.scripts, rc.bodies
            );
            println!("    pool ours {}", pool_summary(&o.pool));
            println!("    pool ref  {}", pool_summary(&r.pool));
            let os = string_head(&o.pool, 12);
            let rs = string_head(&r.pool, 12);
            println!("    strings ours head={os:?}");
            println!("    strings ref  head={rs:?}");
            if std::env::var("FULL").is_ok() {
                println!("    strings ours all={:?}", string_head(&o.pool, 10_000));
                println!("    strings ref  all={:?}", string_head(&r.pool, 10_000));
                println!("    ns ours all={:?}", ns_list(&o.pool));
                println!("    ns ref  all={:?}", ns_list(&r.pool));
                println!("    nssets ours all={:?}", nsset_list(&o.pool));
                println!("    nssets ref  all={:?}", nsset_list(&r.pool));
                println!("    mn ours all={:?}", mn_list(&o.pool));
                println!("    mn ref  all={:?}", mn_list(&r.pool));
                println!("    bodies ours {}", body_summary(obytes));
                println!("    bodies ref  {}", body_summary(rbytes));
                println!("    ruffle ours {}", ruffle_summary(obytes));
                println!("    ruffle ref  {}", ruffle_summary(rbytes));
            }
            println!("    tail bytes ours={} ref={}", o.tail.len(), r.tail.len());
        }
        (a, b) => {
            println!(
                "    decode ours={} ref={}",
                if a.is_ok() { "ok" } else { "FAIL" },
                if b.is_ok() { "ok" } else { "FAIL" },
            );
        }
    }
    false
}
