//! Shared fixture builders + reference-tool location for the
//! digest parity tests. Fixtures mirror the probe SWCs: a small
//! catalog with components, externs (tossed on read), two
//! scripts, metadata, two digests and file entries, at fixed
//! DOS entry times so both tools see identical inputs.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

pub use super::digest_catalog_mask::mask_catalog;

pub const CATALOG: &str = include_str!("fixture_catalog.xml");

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Fresh scratch dir under the process temp dir.
#[must_use]
pub fn scratch(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir =
        std::env::temp_dir().join(format!("digest-cli-test-{}-{tag}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

pub fn cleanup(dir: &Path) {
    // Read-only fixtures need their modes restored first.
    use std::os::unix::fs::PermissionsExt as _;
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755));
    let _ = std::fs::remove_dir_all(dir);
}

fn dos(year: u16, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> zip::DateTime {
    zip::DateTime::from_date_and_time(year, month, day, hour, minute, second)
        .expect("valid dos time")
}

/// Write a SWC zip with catalog + library + two asset entries at
/// fixed DOS times (entry order: catalog, library, include,
/// icon — the order the probes used).
pub fn write_swc(path: &Path, catalog: &str) {
    write_swc_entries(
        path,
        &[
            (
                "catalog.xml",
                catalog.as_bytes().to_vec(),
                (2024, 1, 2, 3, 4, 6),
            ),
            (
                "library.swf",
                b"FAKE-LIBRARY-SWF-BYTES".to_vec(),
                (2024, 1, 2, 3, 4, 8),
            ),
            (
                "include.txt",
                b"include-payload\n".to_vec(),
                (2024, 1, 2, 3, 4, 10),
            ),
            (
                "icons/widget.png",
                b"\x89PNG-fake".to_vec(),
                (2024, 1, 2, 3, 4, 12),
            ),
        ],
    );
}

/// Write a SWC from `(name, bytes, dos tuple)` entries in order.
pub type DosTuple = (u16, u8, u8, u8, u8, u8);

pub fn write_swc_entries(path: &Path, entries: &[(&str, Vec<u8>, DosTuple)]) {
    let file = std::fs::File::create(path).expect("swc file");
    let mut zip = zip::ZipWriter::new(file);
    for (name, bytes, (y, mo, d, h, mi, s)) in entries {
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .last_modified_time(dos(*y, *mo, *d, *h, *mi, *s));
        zip.start_file(*name, options).expect("entry");
        zip.write_all(bytes).expect("entry bytes");
    }
    zip.finish().expect("zip finish");
}

/// Exploded SWC directory with deterministic file mtimes.
pub fn write_exploded(dir: &Path, catalog: &str) {
    std::fs::create_dir_all(dir.join("icons")).expect("icons dir");
    let put = |name: &str, bytes: &[u8], mtime: u64| {
        let p = dir.join(name);
        std::fs::write(&p, bytes).expect("exploded file");
        set_mtime(&p, mtime);
    };
    put("catalog.xml", catalog.as_bytes(), 1_700_000_000);
    put("library.swf", b"FAKE-LIBRARY-SWF-BYTES", 1_700_000_100);
    put("include.txt", b"include-payload\n", 1_700_000_200);
}

fn set_mtime(path: &Path, secs: u64) {
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .expect("open for utime");
    let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs);
    let times = std::fs::FileTimes::new().set_modified(at);
    file.set_times(times).expect("set mtime");
}

pub fn write_rsl(dir: &Path) -> PathBuf {
    let p = dir.join("rsl.bin");
    std::fs::write(&p, b"hello-rsl-bytes\n").expect("rsl");
    p
}

/// The release SDK `digest` launcher, when present in this
/// environment (shared locator, `$FLEX_HOME`, else
/// `$HOME/Applications/apache-flex-sdk-4.16.1-bin`).
#[must_use]
pub fn reference_tool() -> Option<PathBuf> {
    golden_harness::reference_sdk::reference_sdk_path("bin/digest")
}

/// One zip entry as `(name, dos time, bytes)`.
pub type EntrySnap = (String, Option<zip::DateTime>, Vec<u8>);

/// Entry snapshot when `path` parses as a zip; otherwise the raw
/// file bytes as one pseudo-entry (corrupt-input comparisons).
#[must_use]
pub fn try_read_entries(path: &Path) -> Option<Vec<EntrySnap>> {
    use std::io::Read as _;
    let file = std::fs::File::open(path).ok()?;
    let mut zip = zip::ZipArchive::new(file).ok()?;
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).ok()?;
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).ok()?;
        out.push((
            entry.name().ok()?.into_owned(),
            entry.last_modified(),
            bytes,
        ));
    }
    Some(out)
}

/// Mask the reference-nondeterministic catalog field: the whole
/// `<file mod>` value. Flex `fromDosTime` leaves the Calendar
/// millisecond field at wall-clock time (Java runs differ in those
/// digits — proven by back-to-back reference runs) and converts
/// through the local zone; the port converts DOS as UTC for
/// reproducibility, shifting the value by the zone
/// offset. Everything else compares raw.
#[must_use]
pub fn mask_file_mods(catalog: &str) -> String {
    let mut out = String::with_capacity(catalog.len());
    let mut rest = catalog;
    while let Some(idx) = rest.find("<file path=") {
        out.push_str(&rest[..idx + "<file path=".len()]);
        rest = &rest[idx + "<file path=".len()..];
        if let Some(mod_at) = rest.find(" mod=\"") {
            let (head, tail) = rest.split_at(mod_at + " mod=\"".len() + 1);
            // Skip the value digits; emit masked.
            let digits = tail.chars().take_while(char::is_ascii_digit).count();
            out.push_str(head);
            out.push_str("###");
            rest = &tail[digits..];
        }
    }
    out.push_str(rest);
    out
}

/// Normalize entry snapshots for comparison: catalog bytes
/// masked, catalog DOS time dropped (it stamps "now"), entries
/// sorted by name (zip offset order is not observable; §5.1).
#[must_use]
pub fn normalized(entries: Vec<EntrySnap>) -> Vec<EntrySnap> {
    let mut out: Vec<EntrySnap> = entries
        .into_iter()
        .map(|(name, time, bytes)| {
            if name == "catalog.xml" {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                (name, None, mask_catalog(&text).into_bytes())
            } else {
                (name, time, bytes)
            }
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

// ---------------------------------------------------------------------------
// Reference-comparison harness (used by the golden tests).
// ---------------------------------------------------------------------------

pub struct Outcome {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
    pub swc: Option<Vec<EntrySnap>>,
    pub exploded_catalog: Option<String>,
}

pub fn run_tool(tool: &Path, args: &[String], cwd: &Path) -> Outcome {
    let output = Command::new(tool)
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run tool");
    Outcome {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        swc: None,
        exploded_catalog: None,
    }
}

/// The port binary under test: `ashworks` (its `digest`
/// subcommand's legacy-argv forwarding is the former
/// `digest` binary's surface).
pub fn ours() -> PathBuf {
    golden_harness::corpus::bin_exe("CARGO_BIN_EXE_ashworks")
}

/// Run the port (`ashworks digest <args>`) in `cwd`.
pub fn run_ours(args: &[String], cwd: &Path) -> Outcome {
    let output = Command::new(ours())
        .arg("digest")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run ashworks digest");
    Outcome {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        swc: None,
        exploded_catalog: None,
    }
}

/// Run `args` (with `{DIR}` substituted by the scratch path)
/// under both tools on freshly-built fixtures; assert parity.
/// `setup` rebuilds the fixture tree; `swc_rel` names the file
/// (or exploded dir) whose post-state is compared.
pub fn compare(tag: &str, setup: &dyn Fn(&Path), args: &[&str], swc_rel: Option<&str>) -> bool {
    let Some(reference) = reference_tool() else {
        golden_harness::reference_sdk::log_reference_skip("digest compare");
        return true;
    };
    let dir = scratch(tag);
    let mut outcomes = Vec::new();
    for which in 0..2 {
        setup(&dir);
        let args: Vec<String> = args
            .iter()
            .map(|a| a.replace("{DIR}", &dir.to_string_lossy()))
            .collect();
        let mut outcome = if which == 0 {
            run_tool(&reference, &args, &dir)
        } else {
            run_ours(&args, &dir)
        };
        if let Some(rel) = swc_rel {
            let target = dir.join(rel);
            if target.is_dir() {
                let cat = std::fs::read_to_string(target.join("catalog.xml")).unwrap_or_default();
                outcome.exploded_catalog = Some(mask_catalog(&cat));
            } else if target.exists() {
                let snap = try_read_entries(&target).unwrap_or_else(|| {
                    vec![(
                        "<raw>".to_string(),
                        None,
                        std::fs::read(&target).unwrap_or_default(),
                    )]
                });
                outcome.swc = Some(normalized(snap));
            }
        }
        outcomes.push(outcome);
    }
    let (a, b) = (&outcomes[0], &outcomes[1]);
    let ok = a.code == b.code
        && a.stdout == b.stdout
        && a.stderr == b.stderr
        && a.swc == b.swc
        && a.exploded_catalog == b.exploded_catalog;
    if !ok {
        eprintln!(
            "{tag} DIFF:\n ref rc={} out={:?} err={:?}\n our rc={} out={:?} err={:?}",
            a.code, a.stdout, a.stderr, b.code, b.stdout, b.stderr
        );
        if a.swc != b.swc {
            eprintln!(
                " swc ref: {:?}\n swc our: {:?}",
                a.swc
                    .as_ref()
                    .map(|v| v.iter().map(|e| e.0.clone()).collect::<Vec<_>>()),
                b.swc
                    .as_ref()
                    .map(|v| v.iter().map(|e| e.0.clone()).collect::<Vec<_>>())
            );
            if let (Some(x), Some(y)) = (&a.swc, &b.swc) {
                for (e1, e2) in x.iter().zip(y.iter()) {
                    if e1 != e2 {
                        eprintln!(
                            " first entry diff {} vs {}\n ref bytes[:400]={:?}\n our bytes[:400]={:?}",
                            e1.0,
                            e2.0,
                            String::from_utf8_lossy(&e1.2)
                                .chars()
                                .take(400)
                                .collect::<String>(),
                            String::from_utf8_lossy(&e2.2)
                                .chars()
                                .take(400)
                                .collect::<String>()
                        );
                        break;
                    }
                }
            }
        }
        if a.exploded_catalog != b.exploded_catalog {
            eprintln!(
                " exploded ref: {:?}\n exploded our: {:?}",
                a.exploded_catalog, b.exploded_catalog
            );
        }
    }
    cleanup(&dir);
    ok
}

pub fn basic_setup(dir: &Path) {
    write_swc(&dir.join("a.swc"), CATALOG);
    write_rsl(dir);
}

pub fn catalog_setup(catalog: String) -> impl Fn(&Path) {
    move |dir| {
        write_swc(&dir.join("a.swc"), &catalog);
        write_rsl(dir);
    }
}
