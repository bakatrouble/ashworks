//! `ashworks-compat` multicall tests: the eight
//! legacy tools are reached through links named after the
//! classic tool (created by `install-links`) or through the
//! explicit `ashworks-compat <tool>` form, with each tool's
//! argv/help/exit-code behavior unchanged.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;

const TOOLS: [&str; 8] = [
    "acompc",
    "amxmlc",
    "asc",
    "asdoc",
    "compc",
    "copylocale",
    "fdb",
    "mxmlc",
];

fn exe() -> PathBuf {
    golden_harness::corpus::bin_exe("CARGO_BIN_EXE_ashworks-compat")
}

fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "ashworks-multicall-{name}-{}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn run(exe: &Path, args: &[&str]) -> std::process::Output {
    Command::new(exe)
        .args(args)
        .output()
        .expect("spawn ashworks-compat")
}

/// Create `link` pointing at `target`: a symlink where the
/// platform allows it unattended, a copy on Windows.
fn make_link(target: &Path, link: &Path) {
    #[cfg(unix)]
    symlink(target, link).expect("create test link");
    #[cfg(not(unix))]
    std::fs::copy(target, link).expect("create test link copy");
}

#[test]
fn explicit_form_and_link_form_agree() {
    let bin = exe();
    let explicit = run(&bin, &["mxmlc", "--help"]);
    assert_eq!(explicit.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&explicit.stdout).contains("Apache Flex Compiler (mxmlc)"),
        "explicit mxmlc --help: {}",
        String::from_utf8_lossy(&explicit.stdout)
    );

    let dir = scratch("links");
    let installed = run(
        &bin,
        &["install-links", "--dir", dir.to_str().expect("utf8 dir")],
    );
    assert!(
        installed.status.success(),
        "install-links: {}",
        String::from_utf8_lossy(&installed.stderr)
    );
    for tool in TOOLS {
        assert!(dir.join(tool).exists(), "link for {tool} created");
    }
    let via_link = run(&dir.join("mxmlc"), &["--help"]);
    assert_eq!(via_link.status.code(), explicit.status.code());
    assert_eq!(via_link.stdout, explicit.stdout);
    assert_eq!(via_link.stderr, explicit.stderr);

    let copylocale = run(&dir.join("copylocale"), &[]);
    assert_eq!(copylocale.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&copylocale.stdout),
        "Usage: copylocale src_locale dst_locale\n"
    );

    let asc = run(&dir.join("asc"), &["--help"]);
    assert_eq!(asc.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&asc.stdout).contains("Usage:\n  asc "));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn install_links_copy_creates_regular_files() {
    let bin = exe();
    let dir = scratch("copy");
    let installed = run(
        &bin,
        &[
            "install-links",
            "--copy",
            "--dir",
            dir.to_str().expect("utf8 dir"),
        ],
    );
    assert!(installed.status.success());
    for tool in TOOLS {
        let path = dir.join(tool);
        let meta = std::fs::symlink_metadata(&path).expect("copy link exists");
        assert!(
            !meta.file_type().is_symlink(),
            "{tool} is a copy, not a link"
        );
    }
    let version = run(&dir.join("mxmlc"), &["--version"]);
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&version.stdout),
        "Version 4.16.1 build 20171115\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn install_links_defaults_to_next_to_the_binary() {
    let dir = scratch("default-dir");
    let fake_exe = dir.join("ashworks-compat");
    std::fs::write(&fake_exe, b"fake multicall").expect("write fake exe");
    let mut out = String::new();
    let mut err = String::new();
    let code = ashworks_compat::dispatch::install_links(&fake_exe, &[], &mut out, &mut err);
    assert_eq!(code, std::process::ExitCode::SUCCESS, "err: {err}");
    for tool in TOOLS {
        let path = dir.join(tool);
        assert!(path.exists(), "link for {tool} created next to exe");
        #[cfg(unix)]
        assert!(
            std::fs::symlink_metadata(&path)
                .expect("link metadata")
                .file_type()
                .is_symlink(),
            "{tool} defaults to a symlink"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unknown_invocations_print_usage_and_exit_2() {
    let bin = exe();
    for args in [&[][..], &["garbage"][..]] {
        let out = run(&bin, args);
        assert_eq!(out.status.code(), Some(2), "args: {args:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("Usage: ashworks-compat <tool>"), "{stderr}");
        assert!(stderr.contains("mxmlc"), "{stderr}");
    }
    let garbage = run(&bin, &["garbage"]);
    assert!(
        String::from_utf8_lossy(&garbage.stderr).contains("unknown tool 'garbage'"),
        "{}",
        String::from_utf8_lossy(&garbage.stderr)
    );

    // An unknown argv[0] stem with no/invalid first argument is
    // the same usage error; with a tool first argument it takes
    // the explicit form.
    let dir = scratch("unknown-stem");
    let bogus = dir.join("bogus-tool");
    make_link(&bin, &bogus);
    let out = run(&bogus, &[]);
    assert_eq!(out.status.code(), Some(2));
    let version = run(&bogus, &["mxmlc", "--version"]);
    assert_eq!(version.status.code(), Some(0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn exe_suffixed_link_dispatches_by_stem() {
    let bin = exe();
    let dir = scratch("exe-stem");
    let link = dir.join("mxmlc.exe");
    make_link(&bin, &link);
    let version = run(&link, &["--version"]);
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&version.stdout),
        "Version 4.16.1 build 20171115\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
