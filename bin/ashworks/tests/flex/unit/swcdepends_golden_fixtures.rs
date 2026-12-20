//! Shared fixture builders + reference-tool location for the
//! swcdepends parity tests. Synthetic SWCs are built with the
//! `flex-swc` writer (`assemble_archive`); hand-written
//! catalogs cover the shapes the writer cannot render
//! (typeless deps, signed digests, corrupt catalogs).

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use flex_swc::write::{CatalogScript, assemble_archive};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Fresh scratch dir under the process temp dir.
#[must_use]
pub fn scratch(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "swcdepends-cli-test-{}-{tag}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

pub fn cleanup(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

pub fn script(
    name: &str,
    modtime: i64,
    defs: &[&str],
    dependencies: &[(&str, &str)],
) -> CatalogScript {
    CatalogScript {
        name: name.to_string(),
        modtime,
        signature_checksum: None,
        defs: defs.iter().map(|d| (*d).to_string()).collect(),
        deps: dependencies
            .iter()
            .map(|(id, ty)| ((*id).to_string(), (*ty).to_string()))
            .collect(),
    }
}

/// Write a synthetic SWC (one `library.swf`) via the flex-swc
/// writer.
pub fn write_swc(dir: &Path, file: &str, scripts: &[CatalogScript]) {
    let names: Vec<String> = scripts.iter().map(|s| s.name.clone()).collect();
    let bytes = assemble_archive(
        scripts,
        &[],
        &[],
        &[],
        &names,
        scripts.first().map_or("Root", |s| &s.name),
        &[],
    );
    std::fs::write(dir.join(file), bytes).expect("write swc");
}

/// Write a SWC with a hand-written catalog (zip entries in
/// `catalog.xml`, `library.swf` order).
pub fn write_catalog_swc(dir: &Path, file: &str, catalog: &str) {
    let path = dir.join(file);
    let f = std::fs::File::create(&path).expect("create swc");
    let mut zip = zip::ZipWriter::new(f);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("catalog.xml", options)
        .expect("catalog entry");
    zip.write_all(catalog.as_bytes()).expect("catalog bytes");
    zip.start_file("library.swf", options)
        .expect("library entry");
    zip.write_all(b"x").expect("library bytes");
    zip.finish().expect("zip finish");
}

/// The a -> b -> c chain: a depends on b (i) and c (s), b on c (e).
pub fn write_chain(dir: &Path) {
    write_swc(
        dir,
        "a.swc",
        &[script(
            "com/A",
            1000,
            &["com.A"],
            &[("com.B", "i"), ("com.C", "s")],
        )],
    );
    write_swc(
        dir,
        "b.swc",
        &[script("com/B", 1000, &["com.B"], &[("com.C", "e")])],
    );
    write_swc(dir, "c.swc", &[script("com/C", 1000, &["com.C"], &[])]);
    std::fs::write(dir.join("empty.xml"), "<flex-config>\n</flex-config>\n").expect("empty config");
}

pub fn catalog_with(scripts_xml: &str) -> String {
    format!(
        "<swc><versions><swc version=\"1.2\"/><flex version=\"4.16.1\" build=\"20171115\"/></versions><libraries><library path=\"library.swf\">{scripts_xml}</library></libraries></swc>"
    )
}

/// The reference `bin/swcdepends` launcher, when present
/// (shared locator, `$FLEX_HOME`, else
/// `$HOME/Applications/apache-flex-sdk-4.16.1-bin`).
#[must_use]
pub fn reference_tool() -> Option<PathBuf> {
    golden_harness::reference_sdk::reference_sdk_path("bin/swcdepends")
}

/// SDK home for the port's flexlib resolution (matching the
/// launcher's `+flexlib=$FLEX_HOME/frameworks` injection).
#[must_use]
pub fn sdk_home() -> Option<PathBuf> {
    reference_tool().map(|tool| {
        tool.parent()
            .expect("bin dir")
            .parent()
            .expect("sdk home")
            .to_path_buf()
    })
}

pub struct Outcome {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

fn sdk_env(cmd: &mut Command) {
    if let Some(home) = sdk_home() {
        let home_s = home.to_string_lossy().into_owned();
        cmd.env("FLEX_HOME", &home_s);
        cmd.env(
            "PLAYERGLOBAL_HOME",
            format!("{home_s}/frameworks/libs/player"),
        );
    }
}

pub fn run_tool(tool: &Path, args: &[String], cwd: &Path) -> Outcome {
    let mut cmd = Command::new(tool);
    cmd.args(args).current_dir(cwd);
    sdk_env(&mut cmd);
    let output = cmd.output().expect("run tool");
    Outcome {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// The port binary under test: `ashworks` (its `deps`
/// subcommand's legacy-argv forwarding is the former
/// `swcdepends` binary's surface).
#[must_use]
pub fn port_tool() -> PathBuf {
    golden_harness::corpus::bin_exe("CARGO_BIN_EXE_ashworks")
}

/// Run the port (`ashworks deps <args>`) in `cwd`, with the
/// same SDK environment [`run_tool`] applies.
pub fn run_port(args: &[String], cwd: &Path) -> Outcome {
    let mut cmd = Command::new(port_tool());
    cmd.arg("deps").args(args).current_dir(cwd);
    sdk_env(&mut cmd);
    let output = cmd.output().expect("run ashworks deps");
    Outcome {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// Run both tools with identical args in the same fixture dir
/// (neither tool mutates its inputs for these fixtures);
/// compare exit/stdout/stderr byte-exactly. Returns true when
/// the reference is absent (golden tests skip, logged via the
/// canonical marker) or all match. [`compare_ran`] exposes the
/// skip so callers can gate side-effect asserts on a real run.
#[must_use]
pub fn compare(args: &[&str], cwd: &Path) -> bool {
    compare_ran(args, cwd).unwrap_or(true)
}

/// [`compare`] over a fixed-fixture arg loop on a dynamic work queue
/// (scoped threads): each compare spawns the reference JVM
/// plus the port binary, so a sequential loop is wall-bound on JVM
/// startup. Results come back in arg order; callers assert in order
/// exactly as the serial loop did. Only for loops whose fixture is
/// fixed before the loop and whose tools do not mutate it (the
/// [`compare`] contract) — never for side-effecting sequences.
pub fn compare_all(arg_sets: &[Vec<&str>], cwd: &Path) -> Vec<bool> {
    // JVM startups in flight: enough to hide startup latency, few
    // enough that concurrent reference JVMs stay cheap.
    const MAX_WORKERS: usize = 8;
    let machine = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let jobs = machine.min(MAX_WORKERS).min(arg_sets.len()).max(1);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut indexed: Vec<(usize, bool)> = Vec::new();
    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(jobs);
        for _ in 0..jobs {
            let next = &next;
            handles.push(scope.spawn(move || {
                let mut local = Vec::new();
                loop {
                    let idx = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(args) = arg_sets.get(idx) else { break };
                    local.push((idx, compare(args, cwd)));
                }
                local
            }));
        }
        for handle in handles {
            indexed.extend(handle.join().expect("compare worker panicked"));
        }
    });
    indexed.sort_by_key(|entry| entry.0);
    indexed.into_iter().map(|(_, ok)| ok).collect()
}

/// Like [`compare`], but `None` when the reference was absent
/// (skipped): dependent side-effect asserts must not run then
/// (`golden_project_config_and_dirs` asserted the
/// generated dir after a skipped compare).
#[must_use]
pub fn compare_ran(args: &[&str], cwd: &Path) -> Option<bool> {
    let Some(reference) = reference_tool() else {
        golden_harness::reference_sdk::log_reference_skip("swcdepends compare");
        return None;
    };
    let owned: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let expected = run_tool(&reference, &owned, cwd);
    let actual = run_port(&owned, cwd);
    if expected.code != actual.code
        || expected.stdout != actual.stdout
        || expected.stderr != actual.stderr
    {
        eprintln!(
            "MISMATCH args={args:?}\n--- reference (exit {}) stdout ---\n{}\n--- port (exit {}) stdout ---\n{}\n--- reference stderr ---\n{}\n--- port stderr ---\n{}",
            expected.code,
            expected.stdout,
            actual.code,
            actual.stdout,
            expected.stderr,
            actual.stderr
        );
        return Some(false);
    }
    Some(true)
}
