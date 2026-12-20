//! Corpus staging: ancestor chains, case discovery, reference compiles
//! and port emission for the ABC fidelity comparison.

/// Per-case reference-compile wall clock (the harness uses 120 s).
const CASE_TIMEOUT_SECS: u64 = 180;

use super::corpus_compare::Case;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Compiled-library ancestor chains for the emitter dance/scopes.
pub(super) struct AncestorSource {
    pub(super) supers: HashMap<String, String>,
}

impl ash_abc_emit::emitter::ClassChainSource for AncestorSource {
    fn chain_for(&self, _package: &str, _class: &str) -> Option<Vec<String>> {
        None
    }

    fn chain_from_base(&self, dotted_base: &str) -> Option<Vec<String>> {
        ash_swc::ancestor_chain(&self.supers, dotted_base)
    }
}

/// Load every `playerglobal.swc` under the player home (10.2 first: the
/// fabricated corpus target), merged with first-entry-wins precedence.
pub(super) fn load_chains() -> AncestorSource {
    let mut supers: HashMap<String, String> = HashMap::new();
    let flex_home = golden_harness::reference_sdk::reference_sdk_home_lossy()
        .to_string_lossy()
        .into_owned();
    let player_home = std::env::var("PLAYERGLOBAL_HOME")
        .unwrap_or_else(|_| format!("{flex_home}/frameworks/libs/player"));
    let mut swcs: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&player_home) {
        for entry in entries.filter_map(Result::ok) {
            let candidate = entry.path().join("playerglobal.swc");
            if candidate.is_file() {
                swcs.push(candidate);
            }
        }
    }
    swcs.sort();
    swcs.sort_by_key(|path| {
        let is_default = path
            .parent()
            .and_then(|parent| parent.file_name())
            .and_then(|name| name.to_str())
            .is_some_and(|name| name == "10.2");
        !is_default
    });
    for swc in swcs {
        if let Ok(map) = ash_swc::superclass_map_from_swc(&swc) {
            ash_swc::merge_superclass_maps(&mut supers, map);
        }
    }
    AncestorSource { supers }
}

/// Valid (`exit == 0`) cases plus their command lines from `cases.tsv`.
pub fn discover_cases(cases_dir: &Path) -> Result<Vec<Case>, String> {
    let tsv = cases_dir
        .parent()
        .ok_or_else(|| "cases dir has no parent".to_string())?
        .join("cases.tsv");
    let text = std::fs::read_to_string(&tsv).map_err(|e| format!("read {}: {e}", tsv.display()))?;
    let mut cases = Vec::new();
    for line in text.lines().skip(1) {
        let mut parts = line.split('\t');
        let (Some(id), Some(command)) = (parts.next(), parts.next()) else {
            continue;
        };
        let fingerprint = cases_dir.join(id).join("fingerprint.json");
        let fp = std::fs::read_to_string(&fingerprint)
            .map_err(|e| format!("read {}: {e}", fingerprint.display()))?;
        if !fp.contains("\"exit\": 0") {
            continue;
        }
        let mut main = String::new();
        let mut flags = Vec::new();
        for token in command.split_whitespace().skip(1) {
            if token.to_ascii_lowercase().ends_with(".as") && main.is_empty() {
                main = token.to_string();
            } else {
                flags.push(token.to_string());
            }
        }
        if main.is_empty() {
            continue;
        }
        cases.push(Case {
            id: id.to_string(),
            dir: cases_dir.join(id),
            main,
            flags,
        });
    }
    cases.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(cases)
}

/// Copy a case tree (minus the fingerprint) into scratch.
pub(super) fn stage_case(case: &Case, work: &Path) -> Result<(), String> {
    if work.exists() {
        std::fs::remove_dir_all(work).map_err(|e| format!("clean {}: {e}", work.display()))?;
    }
    std::fs::create_dir_all(work).map_err(|e| format!("mkdir {}: {e}", work.display()))?;
    let mut stack = vec![case.dir.clone()];
    while let Some(dir) = stack.pop() {
        let entries =
            std::fs::read_dir(&dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.file_name().and_then(|n| n.to_str()) == Some("fingerprint.json") {
                continue;
            }
            let rel = path
                .strip_prefix(&case.dir)
                .map_err(|e| format!("rel {}: {e}", path.display()))?;
            let dest = work.join(rel);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
            }
            std::fs::copy(&path, &dest).map_err(|e| format!("copy {}: {e}", path.display()))?;
        }
    }
    Ok(())
}

/// Parse every `.as` file under `work` (helpers, includes live beside the
/// main source). Files that fail to parse are skipped: the reference
/// still compiles them (e.g. `include` fragments), which surfaces as an
/// honest per-unit gap, not a tool crash.
pub(super) fn parse_sources(work: &Path) -> Vec<(String, ash_asc_parser::ast::Program)> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut stack = vec![work.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("as") {
                files.push(path);
            }
        }
    }
    files.sort();
    let mut out = Vec::new();
    for path in files {
        let Ok(src) = std::fs::read_to_string(&path) else {
            continue;
        };
        if let Ok(prog) = ash_asc_parser::parser::parse(&src) {
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("unit")
                .to_string();
            out.push((name, prog));
        }
    }
    out
}

/// Emit one ABC per parsed file sharing one index (mirrors
/// `abc_emit_file --multi` plus the ancestor chains). Units other than the
/// case main mark classes type-referenced by another unit as placeholders
/// (script slot `0` with a self-lookup dance), mirroring the reference's
/// joint compilation where forward references leave placeholder slots.
/// Units the reference compile emits: the main unit plus every unit whose
/// classes its references name, transitively (`compiler` links only what
/// the main file reaches; omitted `trace` statements reference nothing).
/// Source texts (`(file stem, text)`) under `work`, for the string-literal
/// rule: metadata strings (`[HostComponent("X")]`) keep unit `X` linked
/// even though the parser drops metadata.
pub(super) fn read_texts(work: &Path) -> Vec<(String, String)> {
    let mut stack = vec![work.to_path_buf()];
    let mut out = Vec::new();
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for path in entries.filter_map(Result::ok).map(|e| e.path()) {
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("as") {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_string();
                if let Ok(text) = std::fs::read_to_string(&path) {
                    out.push((stem, text));
                }
            }
        }
    }
    out
}

/// Defined/referenced censuses of one program, from semantics facts.
fn program_censuses(
    prog: &ash_asc_parser::ast::Program,
) -> (Vec<ash_ids::QName>, HashSet<ash_ids::QName>) {
    let mut resolver = ash_asc_semantics::semantics::Resolver::new();
    resolver.add_source("", prog);
    let lowering = resolver.lowering(None, None);
    (
        ash_abc_emit::emitter::defined_classes_from_facts(&lowering.classes),
        lowering.referenced.iter().copied().collect(),
    )
}

pub(super) fn reachable_units(
    sources: &[(String, ash_asc_parser::ast::Program)],
    main_stem: &str,
    texts: &[(String, String)],
) -> Vec<bool> {
    let censuses: Vec<_> = sources
        .iter()
        .map(|(_, prog)| program_censuses(prog))
        .collect();
    let defs: Vec<Vec<ash_ids::QName>> = censuses.iter().map(|(d, _)| d.clone()).collect();
    let refs: Vec<HashSet<ash_ids::QName>> = censuses.iter().map(|(_, r)| r.clone()).collect();
    let mut keep: Vec<bool> = sources.iter().map(|(name, _)| name == main_stem).collect();
    // A file with no class or interface is its own unit (namespace or
    // script-only), unless another source textually `include`s it.
    let included = |stem: &str| {
        texts.iter().any(|(_, text)| {
            text.contains(&format!("include \"{stem}.as\""))
                || text.contains(&format!("include '{stem}.as'"))
        })
    };
    for (v, (name, _)) in sources.iter().enumerate() {
        if defs[v].is_empty() && !included(name) {
            keep[v] = true;
        }
    }
    let mut changed = true;
    while changed {
        changed = false;
        for user in 0..sources.len() {
            if !keep[user] {
                continue;
            }
            for owner in 0..sources.len() {
                if keep[owner] {
                    continue;
                }
                let quoted = |text: &str, name: &str| text.contains(&format!("\"{name}\""));
                let user_text = texts
                    .iter()
                    .filter(|(stem, _)| stem == &sources[user].0)
                    .map(|(_, text)| text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                let hit = defs[owner].iter().any(|def| {
                    quoted(&user_text, def.name.as_str())
                        || refs[user].contains(&ash_ids::QName::from_parts("", def.name.as_str()))
                        || refs[user].contains(def)
                });
                if hit {
                    keep[owner] = true;
                    changed = true;
                }
            }
        }
    }
    keep
}

pub(super) fn emit_ours(
    sources: &[(String, ash_asc_parser::ast::Program)],
    chains: &AncestorSource,
    main_stem: &str,
    keep: &[bool],
) -> Vec<(String, Vec<u8>)> {
    let censuses: Vec<(Vec<ash_ids::QName>, HashSet<ash_ids::QName>)> = sources
        .iter()
        .map(|(_, prog)| program_censuses(prog))
        .collect();
    let mut out = Vec::new();
    for (unit_idx, (name, prog)) in sources.iter().enumerate() {
        if !keep[unit_idx] {
            continue;
        }
        let mut emitter = ash_abc_emit::emitter::Emitter::new();
        emitter.set_debug(true);
        emitter.set_chain_source(Some(chains));
        for (_, other) in sources {
            emitter.index_program(other);
        }
        // Only non-main units can hold placeholders (the main is always
        // compiled first, before any reference to its classes).
        if name != main_stem {
            let mut holders = HashSet::new();
            for def in &censuses[unit_idx].0 {
                let seen = censuses.iter().enumerate().any(|(j, (_, r))| {
                    j != unit_idx && r.contains(&ash_ids::QName::from_parts("", def.name.as_str()))
                });
                if seen {
                    holders.insert(def.dotted().to_string());
                }
            }
            emitter.set_placeholders(holders);
        }
        let Ok(stats) = emitter.emit_indexed(prog) else {
            continue;
        };
        let _ = stats;
        out.push((format!("{name}.ours"), emitter.finish()));
    }
    out
}

/// Run the reference compiler (`-optimize=false`, one DoABC per unit) and
/// split the `ref.swf` into per-unit ABCs.
pub(super) fn emit_reference(
    case: &Case,
    work: &Path,
    unoptimized: bool,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let flex_home = golden_harness::reference_sdk::reference_sdk_home_lossy()
        .to_string_lossy()
        .into_owned();
    let java = std::env::var("JAVA_COV")
        .unwrap_or_else(|_| String::from("/usr/lib/jvm/java-8-openjdk/jre/bin/java"));
    let jar = format!("{flex_home}/lib/mxmlc.jar");
    if !Path::new(&jar).is_file() {
        return Err(format!("reference mxmlc.jar missing: {jar}"));
    }
    let ref_swf = work.join("ref.swf");
    let mut args = vec![
        "-Xmx384m".to_string(),
        "-Dsun.io.useCanonCaches=false".to_string(),
        "-Djava.util.Arrays.useLegacyMergeSort=true".to_string(),
        "-jar".to_string(),
        jar,
        format!("+flexlib={flex_home}/frameworks"),
    ];
    if unoptimized {
        args.push("-optimize=false".to_string());
    }
    args.extend(case.flags.clone());
    args.push(format!("-output={}", ref_swf.display()));
    args.push(case.main.clone());
    let mut child = std::process::Command::new(&java)
        .args(&args)
        .current_dir(work)
        .env("FLEX_HOME", &flex_home)
        .env(
            "PLAYERGLOBAL_HOME",
            format!("{flex_home}/frameworks/libs/player"),
        )
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("spawn java: {e}"))?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(CASE_TIMEOUT_SECS);
    loop {
        if let Some(status) = child.try_wait().map_err(|e| format!("wait java: {e}"))? {
            if !status.success() && !ref_swf.is_file() {
                return Err("reference compile failed".to_string());
            }
            break;
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            return Err("reference compile timed out".to_string());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    split_doabcs(&ref_swf)
}

/// Split a SWF's `DoABC2` tags into `(tag name, payload)` pairs.
pub(super) fn split_doabcs(swf: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let bytes = std::fs::read(swf).map_err(|e| format!("read {}: {e}", swf.display()))?;
    let dec =
        swf::decompress_swf(&bytes[..]).map_err(|e| format!("parse {}: {e:?}", swf.display()))?;
    let movie = swf::parse_swf(&dec).map_err(|e| format!("parse {}: {e:?}", swf.display()))?;
    let mut out = Vec::new();
    for tag in &movie.tags {
        if let swf::Tag::DoAbc2(body) = tag {
            let enc = swf::SwfStr::encoding_for_version(movie.header.version());
            out.push((body.name.to_string_lossy(enc), body.data.to_vec()));
        }
    }
    Ok(out)
}
