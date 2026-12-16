//! Reference runner (binary SDK at `$FLEX_HOME`) and the
//! compare-one-case parity check.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::corpus::{Case, case_dir, sdk_src_dir};
use crate::inflate::swf_uncompressed;
use crate::normalize::{NormRoots, canonicalize_link_report, normalize};
use crate::sha256::sha256_hex;
use crate::spec::{json_bool, json_int, json_str, json_windows};
use crate::swf::{
    mask_embed_css_hash_digits, mask_swf, masked_swf_digest, masked_tag_payloads, tag_payloads,
};
use crate::swf_diff::describe_swf_diff;

/// Locate the reference `bin/mxmlc`. `None` when the binary SDK is not provisioned.
#[must_use]
pub fn blessed_mxmlc() -> Option<PathBuf> {
    let flex_home = std::env::var("FLEX_HOME").ok()?;
    let bin = Path::new(&flex_home).join("bin").join("mxmlc");
    if bin.is_file() { Some(bin) } else { None }
}

/// True when reference-compare tests must run strictly (CI with SDK).
#[must_use]
pub fn require_reference() -> bool {
    std::env::var("GOLDEN_REQUIRE_REFERENCE").as_deref() == Ok("1")
}

/// Compile one corpus case with the reference SDK in an isolated workdir.
///
/// Stages the case's files per its corpus staging plan
/// ([`Case::staged_files`]: main source at its `root:`-relative path
/// plus `pkg:`/`sib:` siblings) into `workdir`, then runs
/// `mxmlc -link-report=link-report.xml -output output.swf
/// <staged-rel-src>` with `PLAYERGLOBAL_HOME` defaulting to
/// `$FLEX_HOME/frameworks/libs/player` (see reference-build.md §7 gotcha).
pub struct ReferenceOutput {
    pub exit_code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub link_report: Option<Vec<u8>>,
    pub swf: Option<Vec<u8>>,
}

/// Locale pinned for every reference compile (see `run_reference`).
pub const REFERENCE_LOCALE: &str = "C";

/// JVM arguments pinned for every reference compile: a constant identity
/// hash makes `Object.hashCode()`-ordered iteration deterministic, and
/// headless AWT keeps image transcoding (`@Embed` jpg) from requiring
/// an X11 display (probed: without it the reference aborts with
/// "Can't connect to X11 window server" on jpg embeds).
pub const REFERENCE_JVM_ARGS: &str =
    "-Djava.awt.headless=true -XX:+UnlockExperimentalVMOptions -XX:hashCode=2";

/// Shell run inside `unshare -Urm`. `$1` is the real per-run directory,
/// `$2` the fixed virtual path it is bind-mounted at, `$3...` the reference
/// command. The mount lives in a private mount namespace, so concurrent runs
/// each see the same source and output path without colliding on disk.
/// No clock is pinned: a frozen clock (faketime --freeze) makes the SDK pick
/// airframework_rb bundles and drop classes; build dates are masked instead.
const NS_SCRIPT: &str = r#"set -eu
mount --make-rprivate /
mount --bind "$1" "$2"
cd "$2"
shift 2
exec "$@""#;

/// Fixed path every reference compile sees its workdir at. Identical across
/// runs, so the `<script name=...>` path embedded in link reports is constant.
/// Reports are still normalized with this root (see `tests/reference.rs`).
#[must_use]
pub fn virtual_workdir() -> PathBuf {
    std::env::temp_dir().join("golden-ref")
}

pub fn run_reference(
    mxmlc: &Path,
    flex_home: &str,
    case: &Case,
    workdir: &Path,
) -> Result<ReferenceOutput, String> {
    std::fs::create_dir_all(workdir)
        .map_err(|e| format!("create golden workdir {}: {e}", workdir.display()))?;
    let real = std::fs::canonicalize(workdir)
        .map_err(|e| format!("canonicalize golden workdir {}: {e}", workdir.display()))?;
    for (src, dest) in case.staged_files(&sdk_src_dir())? {
        let dst = real.join(&dest);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create stage dir {}: {e}", parent.display()))?;
        }
        std::fs::copy(&src, &dst)
            .map_err(|e| format!("stage golden source {}: {e}", src.display()))?;
    }
    let base = case.staged_rel_src();
    let virt = virtual_workdir();
    std::fs::create_dir_all(&virt)
        .map_err(|e| format!("create virtual workdir {}: {e}", virt.display()))?;
    let link = real.join("link-report.xml");
    let swf = real.join("output.swf");
    // Clean stale outputs so a failed compile cannot reuse a previous SWF.
    let _ = std::fs::remove_file(&link);
    let _ = std::fs::remove_file(&swf);
    let player_global = std::env::var("PLAYERGLOBAL_HOME")
        .unwrap_or_else(|_| format!("{flex_home}/frameworks/libs/player"));
    let mut command = Command::new("unshare");
    command
        .args(["-Urm", "sh", "-c", NS_SCRIPT, "golden-ref"])
        .arg(&real)
        .arg(&virt)
        .arg(mxmlc)
        .arg(format!(
            "-link-report={}",
            virt.join("link-report.xml").display()
        ))
        .arg(format!("-output={}", virt.join("output.swf").display()));
    // `sourcepath:<entry>` flags: extra source-path roots for
    // leading-slash embed resolution (`EmbedUtil.java:60-72`).
    for entry in case.source_path_entries() {
        command.arg(format!(
            "-source-path+={}",
            virt.join(entry).display()
        ));
    }
    let output = command
        .arg(base)
        .stdin(Stdio::null())
        .env("PLAYERGLOBAL_HOME", player_global)
        // Pin the reference JVM's locale and identity-hash algorithm so the
        // compile is deterministic. Probe on the reference SDK: under the
        // default en_US locale and default identity hash, ~30-40% of
        // `spark-form` compiles emit a second ABC body shape; under
        // `LC_ALL=C` or a constant identity hash (`hashCode=2`) that shape
        // never appears (0 of 40-100 runs). Java's `Object.hashCode()`
        // ordering is the process-level source of the variation.
        .env("LC_ALL", REFERENCE_LOCALE)
        .env("SETUP_SH_VMARGS", REFERENCE_JVM_ARGS)
        .output()
        .map_err(|e| format!("run unshare for blessed mxmlc {}: {e}", mxmlc.display()))?;
    Ok(ReferenceOutput {
        exit_code: output.status.code().unwrap_or(-1),
        stdout: output.stdout,
        stderr: output.stderr,
        link_report: std::fs::read(&link).ok(),
        swf: std::fs::read(&swf).ok(),
    })
}

/// Compare one live reference run against its reference artifacts.
/// Returns a list of mismatch descriptions (empty = parity).
#[must_use]
pub fn compare_case(case: &Case, live: &ReferenceOutput, roots: &NormRoots) -> Vec<String> {
    let mut problems = Vec::new();
    let dir = case_dir(case.name);
    let spec = std::fs::read_to_string(dir.join("spec.json")).unwrap_or_default();
    let want_exit = json_int(&spec, "blessed_exit");

    if Some(i64::from(live.exit_code)) != want_exit {
        problems.push(format!(
            "exit code: blessed {}, live {}",
            want_exit.map_or("?".into(), |e| e.to_string()),
            live.exit_code
        ));
    }

    let check_text =
        |label: &str, blessed_name: &str, live_bytes: &[u8], problems: &mut Vec<String>| {
            match std::fs::read(dir.join(blessed_name)) {
                Ok(blessed) => {
                    // Re-normalize both sides so stored artifacts stay comparable
                    // after harness normalizer changes (normalize is idempotent).
                    let want = normalize(&String::from_utf8_lossy(&blessed), &NormRoots::default());
                    let got = normalize(&String::from_utf8_lossy(live_bytes), roots);
                    if want != got {
                        problems.push(format!(
                            "{label} mismatch: blessed {} bytes, live {} bytes",
                            want.len(),
                            got.len()
                        ));
                    }
                }
                Err(_) => problems.push(format!("{label}: missing blessed file {blessed_name}")),
            }
        };
    check_text("stdout", "stdout.txt", &live.stdout, &mut problems);
    check_text("stderr", "stderr.txt", &live.stderr, &mut problems);

    match (
        &live.link_report,
        std::fs::read(dir.join("link-report.xml")).ok(),
    ) {
        (Some(live_lr), Some(blessed_lr)) => {
            // Reference text is already normalized; re-canonicalize both sides
            // so stored artifacts stay comparable after harness changes.
            let want = canonicalize_link_report(
                &String::from_utf8_lossy(&blessed_lr),
                &NormRoots::default(),
            );
            let got = canonicalize_link_report(&String::from_utf8_lossy(live_lr), roots);
            if want != got {
                problems.push(format!(
                    "link-report mismatch: blessed {} bytes, live {} bytes",
                    want.len(),
                    got.len()
                ));
            }
        }
        (Some(_), None) => problems.push("link-report: live produced one, none blessed".into()),
        (None, Some(_)) => problems.push("link-report: blessed has one, live produced none".into()),
        (None, None) => {}
    }

    let blessed_swf = std::fs::read(dir.join("output.swf")).ok();
    compare_swf(
        live.swf.as_ref(),
        blessed_swf.as_deref(),
        &spec,
        &mut problems,
    );
    problems
}

/// Verdict for a `swf_stable=false` case (bimodal codegen, no stored
/// masked hash): both-sides masked-body digest equality plus
/// masked-length equality, never raw compressed size. Measured Java
/// variance on the one such case (40 runs per mode, binary SDK
/// 4.16.1): ProductInfo compile date (`SimpleMovie.java:175`,
/// `System.currentTimeMillis()`), `<dc:date>` text
/// (`MetadataConfiguration.java:121`), and DoABC renumbering under
/// hash-order iteration (30,633 differing bytes at identical
/// decompressed length, identical canonical ABC hash; either the
/// `LC_ALL=C` or the `hashCode=2` pin in [`run_reference`] removes
/// the second shape entirely). [`masked_swf_digest`] masks exactly
/// those fields tag-aware; any other content change — including a
/// same-size one — diverges, as it does on the stable path, which
/// likewise never compares compressed size.
#[must_use]
pub fn swf_stable_problems(live_swf: &[u8], blessed_swf: Option<&[u8]>, spec: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let digest_ok = match (blessed_swf, masked_swf_digest(live_swf)) {
        (Some(blessed), Some(live_digest)) => {
            masked_swf_digest(blessed).is_some_and(|d| d == live_digest)
        }
        _ => false,
    };
    if !digest_ok {
        let mut problem = "swf masked-body digest mismatch (swf_stable=false)".to_string();
        if let Some(blessed) = blessed_swf
            && let Some(desc) = describe_swf_diff(live_swf, blessed)
        {
            let _ = write!(problem, "; swf-inspect: {desc}");
        }
        problems.push(problem);
    }
    let body: Option<Vec<u8>> = if live_swf.starts_with(b"CWS") {
        swf_uncompressed(live_swf)
    } else if live_swf.starts_with(b"FWS") {
        live_swf.get(8..).map(<[u8]>::to_vec)
    } else {
        None
    };
    let masked_len = body.as_deref().map(|b| mask_swf(b, &[]).len());
    match json_int(spec, "swf_uncompressed_bytes") {
        Some(want) if usize::try_from(want).ok() == masked_len => {}
        other => problems.push(format!(
            "swf masked size: blessed {other:?}, live {masked_len:?}"
        )),
    }
    problems
}

/// Compare the live SWF against its reference masked-payload hash (or,
/// for `swf_stable=false` cases, [`swf_stable_problems`]). On a
/// hash mismatch, append the first semantic divergence (tag index +
/// code + field, plus ABC unit/body/method for `DoABC`) from
/// `swf-inspect` when both byte streams are available.
fn compare_swf(
    live_swf: Option<&Vec<u8>>,
    blessed_swf: Option<&[u8]>,
    spec: &str,
    problems: &mut Vec<String>,
) {
    match live_swf {
        Some(swf) => {
            match swf_uncompressed(swf) {
                Some(payload) => {
                    if json_bool(spec, "swf_stable") == Some(false) {
                        problems.extend(swf_stable_problems(swf, blessed_swf, spec));
                        return;
                    }
                    let windows = json_windows(spec, "swf_volatile_windows");
                    let masked = mask_swf(&payload, &windows);
                    let got_hash = sha256_hex(&masked);
                    let mut fallback_accepted = false;
                    match json_str(spec, "swf_masked_sha256") {
                        Some(want) if want == got_hash => {}
                        Some(want) => {
                            // Both-sides fallback for the one Java-dictated
                            // SWF segment the stored hash cannot absorb:
                            // `_embed_css_` mangled-name hash digits over
                            // absolute resolved paths (EMBED-MANGLED-HASH).
                            // Zero them on the already-masked payloads of
                            // both sides (length-preserving); equality
                            // afterwards means the mismatch was solely
                            // those digits. Anything else still pushes.
                            let embed_only = blessed_swf.and_then(swf_uncompressed).is_some_and(
                                |blessed_payload| {
                                    mask_embed_css_hash_digits(&mask_swf(
                                        &blessed_payload,
                                        &windows,
                                    )) == mask_embed_css_hash_digits(&masked)
                                },
                            );
                            // Both-sides structural fallback for the two
                            // comparator masks the stored hash cannot absorb:
                            // ABC debug-file paths (ABC-DEBUG-PATH, canonical
                            // hashes now mask the workdir directory on both
                            // sides) and host-font SVG glyph scale
                            // (SVG-SHAPE-SCALE, shape/sprite equivalence
                            // modulo one uniform scale). Every tag pair must
                            // pass; anything else still pushes below.
                            let structural_only = blessed_swf
                                .and_then(swf_uncompressed)
                                .is_some_and(|blessed_payload| {
                                    masked_payloads_equivalent(&blessed_payload, &payload, &windows)
                                });
                            fallback_accepted = embed_only || structural_only;
                            if !fallback_accepted {
                                let mut problem = format!(
                                    "swf masked-payload sha256 mismatch: blessed {want} live {got_hash}"
                                );
                                if let Some(blessed_bytes) = blessed_swf
                                    && let Some(desc) = describe_swf_diff(swf, blessed_bytes)
                                {
                                    let _ = write!(problem, "; swf-inspect: {desc}");
                                }
                                problems.push(problem);
                            }
                        }
                        None => problems.push("swf: live produced output.swf, none blessed".into()),
                    }
                    match json_int(spec, "swf_uncompressed_bytes") {
                        Some(want) if usize::try_from(want).ok() == Some(masked.len()) => {}
                        // A fallback-accepted mismatch changes payload length
                        // by construction (path lengths / coordinate widths).
                        _ if fallback_accepted => {}
                        other => problems.push(format!(
                            "swf masked size: blessed {:?}, live {}",
                            other,
                            masked.len()
                        )),
                    }
                }
                None => problems.push("swf: live output is not a CWS SWF".into()),
            }
        }
        None => {
            if json_str(spec, "swf_masked_sha256").is_some() {
                problems.push("swf: blessed has output.swf, live produced none".into());
            }
        }
    }
}

/// Tag-by-tag equivalence of two raw SWF payloads under the structural
/// comparator masks: identical tag codes, and per tag either masked
/// payload equality (dc-date + volatile windows), canonical ABC
/// equality on the raw payloads (debug paths masked, `ABC-DEBUG-PATH`),
/// DefineShape3 equivalence modulo one uniform coordinate scale, or
/// DefineSprite equivalence modulo placement scale (`SVG-SHAPE-SCALE`).
/// Any other differing tag fails the pair. Tags are split on the raw
/// bodies first: whole-body masking shifts later offsets.
fn masked_payloads_equivalent(blessed: &[u8], live: &[u8], windows: &[(usize, usize)]) -> bool {
    let (Some(a), Some(b)) = (
        masked_tag_payloads(blessed, windows),
        masked_tag_payloads(live, windows),
    ) else {
        return false;
    };
    let (Some(raw_a), Some(raw_b)) = (tag_payloads(blessed), tag_payloads(live)) else {
        return false;
    };
    a.len() == b.len()
        && raw_a.len() == a.len()
        && a.iter()
            .zip(b.iter())
            .zip(raw_a.iter().zip(raw_b.iter()))
            .all(|(((ca, pa), (cb, pb)), ((_, ra), (_, rb)))| {
                ca == cb
                    && (pa == pb
                        || match ca {
                            82 => {
                                matches!(
                                    (
                                        crate::abc_canon::doabc_sha256(ra),
                                        crate::abc_canon::doabc_sha256(rb)
                                    ),
                                    (Ok(x), Ok(y)) if x == y
                                )
                            }
                            32 => crate::shape_cmp::define_shape3_equivalent_modulo_scale(ra, rb),
                            39 => crate::sprite_cmp::define_sprite_equivalent_modulo_scale(ra, rb),
                            _ => false,
                        })
            })
}
