//! ABC verifier runner: verify every `DoAbc`/`DoAbc2` unit of the given
//! SWF files (via the `swf` crate) and/or raw `.abc` files.
//!
//! Run with:
//! `cargo run -p ash-abc-core --example ash_verify -- <path>...`
//!
//! Paths may be `.swf` files, `.abc` files, or directories (walked
//! recursively for both extensions). Prints one line per unit plus a
//! summary; exits 1 when any unit fails, 0 when all pass, 2 on misuse.

use std::path::{Path, PathBuf};

fn collect(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = paths.to_vec();
    while let Some(p) = stack.pop() {
        if p.is_dir() {
            let Ok(rd) = std::fs::read_dir(&p) else {
                eprintln!("skip unreadable dir {}", p.display());
                continue;
            };
            for entry in rd.filter_map(Result::ok) {
                stack.push(entry.path());
            }
        } else {
            out.push(p);
        }
    }
    out.sort();
    out.retain(|p| {
        p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("swf") || e.eq_ignore_ascii_case("abc"))
    });
    out
}

struct Unit {
    label: String,
    data: Vec<u8>,
}

fn units_of(path: &Path) -> Vec<Unit> {
    let Ok(bytes) = std::fs::read(path) else {
        eprintln!("skip unreadable {}", path.display());
        return Vec::new();
    };
    let is_swf = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("swf"));
    if !is_swf {
        return vec![Unit {
            label: path.display().to_string(),
            data: bytes,
        }];
    }
    let buf = match swf::decompress_swf(&bytes[..]) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("skip {}: decompress {e}", path.display());
            return Vec::new();
        }
    };
    let movie = match swf::parse_swf(&buf) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("skip {}: parse {e}", path.display());
            return Vec::new();
        }
    };
    let mut out = Vec::new();
    for tag in &movie.tags {
        match tag {
            swf::Tag::DoAbc(data) => out.push(Unit {
                label: format!("{}!DoAbc", path.display()),
                data: data.to_vec(),
            }),
            swf::Tag::DoAbc2(do_abc) => out.push(Unit {
                label: format!("{}!{:?}", path.display(), do_abc.name),
                data: do_abc.data.to_vec(),
            }),
            _ => {}
        }
    }
    out
}

fn main() {
    let args: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    if args.is_empty() {
        eprintln!("usage: ash_verify <swf-or-abc-path>...");
        std::process::exit(2);
    }
    let files = collect(&args);
    if files.is_empty() {
        eprintln!("no .swf/.abc files under the given paths");
        std::process::exit(2);
    }
    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut bodies = 0usize;
    let mut instructions = 0usize;
    let mut error_kinds: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    for path in &files {
        for unit in units_of(path) {
            match ash_abc_core::verify::verify_abc(&unit.data) {
                Ok(report) => {
                    bodies += report.bodies_checked;
                    instructions += report.instructions_checked;
                    if report.is_ok() {
                        passed += 1;
                        println!(
                            "PASS {} (bodies={}, instructions={}, max_stack_seen={})",
                            unit.label,
                            report.bodies_checked,
                            report.instructions_checked,
                            report.max_stack_seen
                        );
                    } else {
                        failed += 1;
                        println!(
                            "FAIL {} (bodies={}, failures={})",
                            unit.label,
                            report.bodies_checked,
                            report.failures.len()
                        );
                        for f in report.failures.iter().take(3) {
                            println!("  body {}: {}", f.body, f.error);
                        }
                        if report.failures.len() > 3 {
                            println!("  ... and {} more", report.failures.len() - 3);
                        }
                        for f in &report.failures {
                            let kind = format!("{}", f.error)
                                .chars()
                                .take_while(|c| *c != ':' && *c != ' ')
                                .collect::<String>();
                            *error_kinds.entry(kind).or_insert(0) += 1;
                        }
                    }
                }
                Err(e) => {
                    failed += 1;
                    println!("FAIL {}: {e}", unit.label);
                }
            }
        }
    }
    println!(
        "units passed: {passed}, failed: {failed}; bodies checked: {bodies}, instructions checked: {instructions}"
    );
    if !error_kinds.is_empty() {
        let mut kinds: Vec<(String, usize)> = error_kinds.into_iter().collect();
        kinds.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        for (kind, n) in &kinds {
            println!("  error kind {kind}: {n}");
        }
    }
    if failed > 0 {
        std::process::exit(1);
    }
}
