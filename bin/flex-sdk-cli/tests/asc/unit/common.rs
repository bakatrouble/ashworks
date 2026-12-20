//! Shared helpers: temp dirs, port binary runs, reference runs, and
//! semantic ABC/SWF summaries (parity is behavioral, not bytes).

use std::path::{Path, PathBuf};

/// Temp directory removed on drop.
pub struct TempDir {
    pub path: PathBuf,
}

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("asc-unit-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("src")).expect("scratch src");
        Self { path }
    }

    pub fn write_src(&self, name: &str, text: &str) {
        std::fs::write(self.path.join("src").join(name), text).expect("write src");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub struct RunResult {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Port binary run with `cwd` set to the fixture root.
pub fn run_port(cwd: &Path, args: &[&str]) -> RunResult {
    let output = std::process::Command::new(golden_harness::corpus::bin_exe(
        "CARGO_BIN_EXE_ashworks-compat",
    ))
    .arg("asc")
    .args(args)
    .env_remove("FLEX_HOME")
    .env_remove("PLAYERGLOBAL_HOME")
    .current_dir(cwd)
    .output()
    .expect("spawn asc (ashworks-compat)");
    RunResult {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// Real binary SDK checkout (shared locator, FLEX-268:
/// `$FLEX_HOME`, else `$HOME/Applications/apache-flex-sdk-4.16.1-bin`).
#[must_use]
pub fn reference_sdk() -> Option<PathBuf> {
    golden_harness::reference_sdk::reference_sdk_home().filter(|home| home.join("bin/asc").exists())
}

/// [`reference_sdk`] with the canonical visible skip (FLEX-268).
#[must_use]
pub fn reference_sdk_or_skip() -> Option<PathBuf> {
    golden_harness::reference_sdk::or_skip(reference_sdk(), "asc probe_compare")
}

/// Reference `bin/asc` run with `cwd` set to the fixture root.
pub fn run_reference(sdk: &Path, cwd: &Path, args: &[&str]) -> RunResult {
    let output = std::process::Command::new(sdk.join("bin/asc"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("spawn reference asc");
    RunResult {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// Mask `(N bytes)`-style size suffixes and root paths in output.
#[must_use]
pub fn normalize_output(text: &str, root: &Path) -> String {
    let root_str = root.to_string_lossy();
    text.replace(root_str.as_ref(), "<ROOT>")
        .split('\n')
        .map(|line| {
            if let Some(open) = line.rfind(", ")
                && line[open..].contains(" bytes written")
            {
                return format!("{}, N bytes written", &line[..open]);
            }
            line.to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Semantic ABC summary: version, sorted constant strings with
/// file-private `$ticket` names dropped, and section counts.
#[must_use]
pub fn abc_summary(bytes: &[u8]) -> String {
    match abc::UnifiedAbc::decode(bytes) {
        Ok(file) => {
            let mut strings: Vec<String> = file
                .pool
                .strings
                .iter()
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .filter(|s| {
                    !s.is_empty()
                        && !s.rsplit('$').next().is_some_and(|tail| {
                            !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit())
                        })
                })
                .collect();
            strings.sort();
            strings.dedup();
            format!(
                "ver={}.{} strings={strings:?} methods={} classes={} scripts={} bodies={}",
                file.minor,
                file.major,
                file.counts().methods,
                file.counts().classes,
                file.counts().scripts,
                file.counts().bodies
            )
        }
        Err(e) => format!("UNDECODABLE {e}"),
    }
}

/// Semantic SWF summary: version, frame rate/count, tag codes,
/// SymbolClass binding, and the DoABC payload's ABC summary.
#[must_use]
pub fn swf_summary(bytes: &[u8]) -> String {
    use std::io::Read as _;
    let raw: Vec<u8> = if bytes.starts_with(b"CWS") {
        let mut out = bytes[..8].to_vec();
        let mut decoder = flate2::read::ZlibDecoder::new(&bytes[8..]);
        let mut body = Vec::new();
        if decoder.read_to_end(&mut body).is_err() {
            return "UNDECODABLE".to_string();
        }
        out.extend_from_slice(&body);
        out
    } else {
        bytes.to_vec()
    };
    if raw.len() < 9 {
        return "UNDECODABLE".to_string();
    }
    let version = raw[3];
    let nbits = usize::from(raw[8] >> 3);
    let rect_bytes = (5 + nbits * 4).div_ceil(8);
    let mut off = 8 + rect_bytes;
    if raw.len() < off + 4 {
        return "UNDECODABLE".to_string();
    }
    let fps_word = u16::from_le_bytes([raw[off], raw[off + 1]]);
    let frames = u16::from_le_bytes([raw[off + 2], raw[off + 3]]);
    off += 4;
    let mut tags: Vec<u16> = Vec::new();
    let mut symbol_class: Option<String> = None;
    let mut doabc: Option<String> = None;
    while off + 2 <= raw.len() {
        let header = u16::from_le_bytes([raw[off], raw[off + 1]]);
        off += 2;
        let code = header >> 6;
        let mut len = usize::from(header & 0x3F);
        if len == 0x3F {
            if off + 4 > raw.len() {
                break;
            }
            len = u32::from_le_bytes([raw[off], raw[off + 1], raw[off + 2], raw[off + 3]]) as usize;
            off += 4;
        }
        if off + len > raw.len() {
            break;
        }
        let data = &raw[off..off + len];
        tags.push(code);
        if code == 82 && data.len() >= 5 {
            let end = data[4..].iter().position(|b| *b == 0).map(|p| p + 4);
            if let Some(end) = end {
                doabc = Some(abc_summary(&data[end + 1..]));
            }
        }
        if code == 76 && data.len() >= 5 {
            let end = data[4..].iter().position(|b| *b == 0).map(|p| p + 4);
            if let Some(end) = end {
                symbol_class = Some(String::from_utf8_lossy(&data[4..end]).into_owned());
            }
        }
        off += len;
        if code == 0 {
            break;
        }
    }
    format!(
        "ver={version} fps_word={fps_word} frames={frames} tags={tags:?} sym={symbol_class:?} doabc={doabc:?}"
    )
}

/// Sorted relative paths under `root` (files only).
#[must_use]
pub fn tree_files(root: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.push(
                    path.strip_prefix(root)
                        .unwrap_or(&path)
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}
