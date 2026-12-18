//! Port-only `-jobs` for `compc` (FLEX-1 remainder; see
//! `docs/workflow/parallelize.md`): same spellings, sentinel,
//! validation shape and precedence as `mxmlc`, and jobs=1 vs
//! jobs=4 equivalence for a library build (exit/stdout/stderr,
//! masked catalog, ABC payloads), including a failing build's
//! first-error determinism. Java `compc` has no `jobs` variable;
//! the launcher table in `args.rs` carries none either — this is
//! the `mxmlc` port-only precedent applied to `compc`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flex_sdk_cli::compc::args::CompcArgs;

fn argv(raw: &[&str]) -> Vec<String> {
    raw.iter().map(std::string::ToString::to_string).collect()
}

fn parse_ok(raw: &[&str]) -> CompcArgs {
    CompcArgs::parse(&argv(raw))
        .unwrap_or_else(|e| panic!("expected accept for {raw:?}, got: {}", e.line))
}

fn parse_err(raw: &[&str], needle: &str) {
    let error = match CompcArgs::parse(&argv(raw)) {
        Ok(a) => panic!("expected rejection for {raw:?}, got {a:?}"),
        Err(error) => error,
    };
    assert!(
        error.line.contains(needle),
        "expected {needle:?} in rejection for {raw:?}, got: {}",
        error.line
    );
}

pub(super) fn run_cli(args: &[String]) -> (ExitCode, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let code = flex_sdk_cli::compc::run(args, &mut out, &mut err);
    (code, out, err)
}

pub(super) fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("compc-jobs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// Minimal flexlib fixture: a one-element `flex-config.xml` plus
/// `count` synthetic SWCs under `libs/` (distinct defs, minimal
/// payloads) so the jobs-honoring bulk load actually fans out.
pub(super) fn flexlib_fixture(dir: &Path, count: usize) -> PathBuf {
    let flexlib = dir.join("flexlib");
    let libs = flexlib.join("libs");
    std::fs::create_dir_all(&libs).expect("libs dir");
    std::fs::write(
        flexlib.join("flex-config.xml"),
        "<flex-config><compiler><strict>true</strict></compiler></flex-config>",
    )
    .expect("flex-config.xml");
    for k in 0..count {
        let name = format!("lib{k}/Dep{k}");
        let script = flex_swc::CatalogScript {
            name: name.clone(),
            modtime: 0,
            signature_checksum: None,
            defs: vec![format!("lib{k}:Dep{k}")],
            deps: Vec::new(),
        };
        let bytes = flex_swc::assemble_archive_with_payloads(
            &[script],
            &[],
            &[],
            &[],
            &[(name, flex_swc::minimal_abc())],
            &format!("_lib{k}_flash_display_Sprite"),
            &[],
        );
        std::fs::write(libs.join(format!("lib{k}.swc")), bytes).expect("synthetic swc");
    }
    flexlib
}

#[test]
fn jobs_spellings_and_effective_values() {
    // Mirrors `mxmlc`'s `jobs_spellings_and_effective_values`:
    // absent = 1, bare = available parallelism, explicit = value.
    let absent = parse_ok(&[]);
    assert_eq!(absent.jobs, None);
    assert_eq!(absent.effective_jobs(), 1);
    let auto = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    for raw in [
        &["-jobs"][..],
        &["--jobs"][..],
        &["-j"][..],
        &["-jobs=auto"][..],
    ] {
        let parsed = parse_ok(raw);
        assert_eq!(parsed.jobs.as_deref(), Some("auto"), "{raw:?}");
        assert_eq!(parsed.effective_jobs(), auto, "{raw:?}");
    }
    for (raw, want) in [
        (&["-jobs=4"][..], 4usize),
        (&["--jobs=2"][..], 2),
        (&["-j=3"][..], 3),
        (&["-jobs=1"][..], 1),
    ] {
        let parsed = parse_ok(raw);
        assert_eq!(
            parsed.jobs.as_deref().map(str::to_string),
            Some(want.to_string()),
            "{raw:?}"
        );
        assert_eq!(parsed.effective_jobs(), want, "{raw:?}");
    }
    // Require-equals: the space form does not consume the value;
    // bare = auto (the stray token is a bare file-spec, which
    // compc ignores by design).
    let parsed = parse_ok(&["--jobs", "4"]);
    assert_eq!(parsed.jobs.as_deref(), Some("auto"));
    assert_eq!(parsed.effective_jobs(), auto);
}

#[test]
fn jobs_duplicates_and_unknown_spellings_match_mxmlc() {
    // Single-set variable: a second occurrence is the reference
    // `must only be set once` error, whatever the spelling mix.
    let only_once = "configuration variable 'jobs' must only be set once";
    for raw in [
        &["-jobs=1", "--jobs=2"][..],
        &["-j=1", "-jobs=2"][..],
        &["-jobs", "-j=3"][..],
    ] {
        parse_err(raw, only_once);
    }
    // Unknown spellings stay unknown (no `compiler.jobs` dotted
    // alias in either CLI; attached short value `-j4` is not a
    // spelling — normalize rewrites it to an unknown long).
    for (raw, var) in [
        (&["-j4"][..], "j4"),
        (&["-jobsz=4"][..], "jobsz"),
        (&["-compiler.jobs=4"][..], "compiler.jobs"),
        (&["--compiler.jobs=4"][..], "compiler.jobs"),
    ] {
        parse_err(raw, &format!("unknown configuration variable '{var}'"));
    }
}

#[test]
fn jobs_invalid_values_rejected_in_reference_style() {
    let dir = scratch("invalid");
    let flexlib = flexlib_fixture(&dir, 0);
    for (flag, shown) in [
        ("-jobs=0", "0"),
        ("-jobs=-2", "-2"),
        ("--jobs=abc", "abc"),
        ("-j=0", "0"),
        ("-jobs=2048", "2048"),
        ("-jobs=1.5", "1.5"),
    ] {
        let (code, out, err) = run_cli(&[
            flag.to_string(),
            format!("--flexlib={}", flexlib.display()),
            "-output=o.swc".to_string(),
        ]);
        assert_eq!(code, ExitCode::from(1), "{flag}: stderr was: {err}");
        assert!(
            err.contains(&format!(
                "command line: Error: variable jobs specifies illegal value '{shown}'"
            )),
            "{flag}: stderr was: {err}"
        );
        assert!(
            err.contains("Use 'compc -help'"),
            "{flag}: help suffix missing: {err}"
        );
        // StartMessage on stdout, after the config-load line —
        // the commit-phase placement `mxmlc`'s `validate_cli`
        // uses (validation runs after the config layers load).
        let loading = out.find("Loading configuration file");
        let start = out.find("Apache Flex compc");
        assert!(
            loading.is_some() && start.is_some() && loading < start,
            "{flag}: stdout was: {out}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn jobs_version_and_help_precede_validation() {
    // Like `mxmlc` (early exits run before `validate_cli`), an
    // invalid `-jobs` does not block `-version`/`-help`.
    let (code, out, _) = run_cli(&argv(&["-version", "-jobs=0"]));
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(out.contains("Version 4.16.1"), "stdout was: {out}");
    let (code, out, _) = run_cli(&argv(&["-help", "-jobs=0"]));
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(out.contains("Apache Flex compc"), "stdout was: {out}");
}

/// Mask the already-volatile catalog stamps: per-script/file
/// modtimes (the generated root stamps `now`), the `dc:date`
/// metadata day, and the SHA-256 digest of `library.swf` (raw
/// SWF bytes are volatile even between two serial builds — the
/// same masked-window effect `mxmlc`'s equivalence harness
/// masks; the ABC payloads below are compared byte for byte).
/// Everything else — defs, deps, checksums — must match.
fn mask_digest(text: &str) -> String {
    let Some(at) = text.find("<digest") else {
        return text.to_string();
    };
    let Some(open_rel) = text[at..].find("value=\"") else {
        return text.to_string();
    };
    let open = at + open_rel + "value=\"".len();
    let Some(close_rel) = text[open..].find('"') else {
        return text.to_string();
    };
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..open]);
    out.push('H');
    out.push_str(&text[open + close_rel..]);
    out
}

pub(super) fn mask_catalog(text: &str) -> String {
    let owned = mask_digest(text);
    let mut out = String::with_capacity(owned.len());
    let mut rest = owned.as_str();
    while !rest.is_empty() {
        let stamp = ["modtime=\"", "mod=\""]
            .iter()
            .find_map(|m| rest.find(m).map(|at| (at, *m)));
        let date = rest.find("<dc:date>");
        let next = match (stamp, date) {
            (Some((a, _)), Some(d)) => a.min(d),
            (Some((a, _)), None) => a,
            (None, Some(d)) => d,
            (None, None) => break,
        };
        out.push_str(&rest[..next]);
        let tail = &rest[next..];
        if let Some(open) = tail.strip_prefix("<dc:date>") {
            let close = open.find("</dc:date>").expect("dc:date close");
            out.push_str("<dc:date>D</dc:date>");
            rest = &open[close + "</dc:date>".len()..];
        } else {
            let marker = if tail.starts_with("modtime=\"") {
                "modtime=\""
            } else {
                "mod=\""
            };
            let after = &tail[marker.len()..];
            let close = after.find('"').expect("modtime close");
            out.push_str(marker);
            out.push('N');
            out.push('"');
            rest = &after[close + 1..];
        }
    }
    out.push_str(rest);
    out
}

pub(super) fn write_sources(dir: &Path, files: &[(&str, &str)]) {
    for (rel, text) in files {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("source parent");
        }
        std::fs::write(&path, text).expect("source file");
    }
}

/// One directory-mode library build's observable projection:
/// exit code, stdout, stderr, masked catalog, and the sorted
/// ABC payloads of `library.swf`.
pub(super) type Projection = (ExitCode, String, String, String, Vec<(String, Vec<u8>)>);

pub(super) fn build_projection(
    flexlib: &Path,
    src: &Path,
    out_dir: &Path,
    jobs_flag: Option<&str>,
    include_classes: &str,
) -> Projection {
    let mut args = vec![
        format!("--flexlib={}", flexlib.display()),
        format!("-output={}", out_dir.display()),
        "-directory=true".to_string(),
        format!("-source-path={}", src.display()),
        format!("-include-classes={include_classes}"),
    ];
    if let Some(flag) = jobs_flag {
        args.push(flag.to_string());
    }
    let (code, out, err) = run_cli(&args);
    let catalog = std::fs::read_to_string(out_dir.join("catalog.xml"))
        .map_or_default(|text| mask_catalog(&text));
    let swf = std::fs::read(out_dir.join("library.swf")).unwrap_or_default();
    let mut payloads = flex_swc::library_script_payloads(&swf);
    payloads.sort();
    (code, out, err, catalog, payloads)
}

#[test]
fn library_jobs_unset_1_and_4_identical() {
    let dir = scratch("equiv");
    let src = dir.join("src");
    write_sources(
        &src,
        &[
            (
                "com/acme/Base.as",
                "package com.acme { public class Base { public function Base() {} \
                 public function value():int { return 1; } } }\n",
            ),
            (
                "com/acme/Mid.as",
                "package com.acme { public class Mid extends Base { \
                 public function Mid() {} override public function value():int { return 2; } } }\n",
            ),
            (
                "com/acme/Leaf.as",
                "package com.acme { public class Leaf extends Mid { \
                 public function Leaf() {} public function extra():int { return value() + 1; } } }\n",
            ),
        ],
    );
    // Six synthetic archives in the flexlib `libs/` dir: the
    // jobs-honoring flat bulk load reads them concurrently.
    let flexlib = flexlib_fixture(&dir, 6);
    let classes = "com.acme.Base,com.acme.Mid,com.acme.Leaf";

    let unset = build_projection(&flexlib, &src, &dir.join("out-unset"), None, classes);
    let serial = build_projection(&flexlib, &src, &dir.join("out-1"), Some("-jobs=1"), classes);
    let parallel = build_projection(&flexlib, &src, &dir.join("out-4"), Some("-jobs=4"), classes);

    assert_eq!(
        unset.0,
        ExitCode::SUCCESS,
        "unset build failed: {}",
        unset.2
    );
    assert!(!unset.4.is_empty(), "library must carry ABC payloads");
    assert!(
        unset
            .4
            .iter()
            .any(|(_, abc)| abc.len() > flex_swc::minimal_abc().len()),
        "driver payload path must produce real ABCs, not fallbacks"
    );
    assert_eq!(unset, serial, "jobs unset vs jobs=1 projections differ");
    assert_eq!(serial, parallel, "jobs=1 vs jobs=4 projections differ");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn failing_build_first_error_identical_across_jobs() {
    let dir = scratch("broken");
    let src = dir.join("src");
    write_sources(
        &src,
        &[
            (
                "com/acme/Broken1.as",
                "package com.acme { public class Broken1 { public function Broken1( { } }\n",
            ),
            (
                "com/acme/Broken2.as",
                "package com.acme { public class Broken2 { public function Broken2( { } }\n",
            ),
        ],
    );
    let flexlib = flexlib_fixture(&dir, 2);
    let classes = "com.acme.Broken1,com.acme.Broken2";

    let unset = build_projection(&flexlib, &src, &dir.join("out-unset"), None, classes);
    let serial = build_projection(&flexlib, &src, &dir.join("out-1"), Some("-jobs=1"), classes);
    let parallel = build_projection(&flexlib, &src, &dir.join("out-4"), Some("-jobs=4"), classes);

    assert_eq!(unset.0, ExitCode::from(1), "broken build must fail");
    // First error in include order, identical for every jobs
    // value: the failure names Broken1, never Broken2.
    assert!(unset.2.contains("Broken1.as"), "stderr was: {}", unset.2);
    assert!(!unset.2.contains("Broken2.as"), "stderr was: {}", unset.2);
    assert_eq!(unset, serial, "jobs unset vs jobs=1 failure differs");
    assert_eq!(serial, parallel, "jobs=1 vs jobs=4 failure differs");
    let _ = std::fs::remove_dir_all(&dir);
}
