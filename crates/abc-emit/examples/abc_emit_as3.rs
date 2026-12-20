//! AS3 → ABC emitter corpus runner: emit ABC for every `*.as` sample (plus
//! `<Script>` bodies of `*.mxml`) under a directory and validate the output
//! with both ABC readers.
//!
//! Run with:
//! `cargo run -p ash-abc-emit --example abc_emit_as3 [<dir>]`
//! (defaults to `$HOME/tmp/flex-samples/as3`; override with
//! `FLEX_SAMPLES_AS3`).
//!
//! For each sample it prints one line:
//! `name methods classes scripts bodies pool_entries bytes status`
//! where `status` is `ok` (both readers accept) or the failure reason.
//! Exit code is 0 unless no sample emitted successfully.

use std::path::{Path, PathBuf};

fn default_dir() -> PathBuf {
    PathBuf::from(std::env::var("FLEX_SAMPLES_AS3").unwrap_or_else(|_| {
        format!(
            "{}/tmp/flex-samples/as3",
            std::env::var("HOME").unwrap_or_default()
        )
    }))
}

/// First `<Script>` block of an MXML file (`<Script>`, `<mx:Script>` or
/// `<s:Script>`), CDATA wrappers stripped.
fn extract_mxml_script(src: &str) -> Option<String> {
    for open in ["<fx:Script>", "<mx:Script>", "<s:Script>", "<Script>"] {
        if let Some(start) = src.find(open) {
            let body_start = start + open.len();
            let close = open.replace('<', "</");
            let end = src[body_start..].find(&close)?;
            let mut body = src[body_start..body_start + end].to_string();
            if let Some(s) = body.strip_prefix("<![CDATA[") {
                body = s.to_string();
            }
            if let Some(s) = body.strip_suffix("]]>") {
                body = s.to_string();
            }
            return Some(body);
        }
    }
    None
}

fn load_source(path: &Path) -> Option<String> {
    let src = std::fs::read_to_string(path).ok()?;
    if path.extension().and_then(|x| x.to_str()) == Some("mxml") {
        return extract_mxml_script(&src);
    }
    Some(src)
}

fn main() {
    let dir: PathBuf = std::env::args()
        .nth(1)
        .map_or_else(default_dir, PathBuf::from);
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| {
            eprintln!("cannot read dir {}: {e}", dir.display());
            std::process::exit(2);
        })
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| matches!(p.extension().and_then(|x| x.to_str()), Some("as" | "mxml")))
        .collect();
    entries.sort();

    println!("as3 → ABC emitter corpus ({})", dir.display());
    println!(
        "{:42} {:>7} {:>7} {:>7} {:>6} {:>5} {:>7}  status",
        "sample", "methods", "classes", "scripts", "bodies", "pool", "bytes"
    );

    let mut ok = 0usize;
    let mut fail = 0usize;
    for path in &entries {
        let Some(file_name) = path.file_name() else {
            continue;
        };
        let name = file_name.to_string_lossy().to_string();
        let Some(src) = load_source(path) else {
            println!(
                "{name:42} {:>7} {:>7} {:>7} {:>6} {:>5} {:>7}  skip (no script)",
                "-", "-", "-", "-", "-", "-"
            );
            continue;
        };
        let src = src.strip_prefix('\u{feff}').unwrap_or(&src);
        let prog = match ash_asc_parser::parser::parse(src) {
            Ok(p) => p,
            Err(e) => {
                fail += 1;
                println!(
                    "{name:42} {:>7} {:>7} {:>7} {:>6} {:>5} {:>7}  parse-fail {e}",
                    "-", "-", "-", "-", "-", "-"
                );
                continue;
            }
        };
        match ash_abc_emit::emit_program(&prog) {
            Ok((bytes, stats)) => {
                let ours = ash_abc_core::UnifiedAbc::round_trip(&bytes).is_ok();
                let ruffle = swf::avm2::read::Reader::new(&bytes).read().is_ok();
                let outcome = if let (true, true) = (ours, ruffle) {
                    ok += 1;
                    "ok".to_string()
                } else {
                    fail += 1;
                    format!("read-fail ours={ours} ruffle={ruffle}")
                };
                println!(
                    "{name:42} {:>7} {:>7} {:>7} {:>6} {:>5} {:>7}  {outcome}",
                    stats.methods,
                    stats.classes,
                    stats.scripts,
                    stats.bodies,
                    stats.pool_entries,
                    bytes.len(),
                );
            }
            Err(e) => {
                fail += 1;
                println!(
                    "{name:42} {:>7} {:>7} {:>7} {:>6} {:>5} {:>7}  emit-fail {e}",
                    "-", "-", "-", "-", "-", "-"
                );
            }
        }
    }
    println!("emitted+accepted: {ok}, failed: {fail}");
    if ok == 0 {
        std::process::exit(1);
    }
}
