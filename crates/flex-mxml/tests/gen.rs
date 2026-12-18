//! MXML → AS3 text-diff golden tests.
//!
//! * Fixture goldens: each `tests/fixtures/*.mxml` must generate the
//!   exact AS3 in `tests/snapshots/gen/*.as` (`BLESS=1` regenerates).
//! * Blessed-corpus goldens: every `mxml`-kind case in `tests/corpus.tsv`
//!   is parsed + generated from `apache-flex-sdk-4.16.1-src`, snapshotted
//!   under `tests/snapshots/gen/blessed/<name>.as` (`BLESS=1` regenerates).
//!   Cases the reference rejects (`blessed_exit != 0` in
//!   `tests/blessed/cases/<name>/spec.json`) are expected to fail our
//!   pipeline too — except `list-with-mxml-binding`, which parses (its
//!   reference failure is single-file isolation, a link-phase gap).
//! * `PROBE=1`: print per-case parse/gen status instead of asserting
//!   (survey tool for writing `docs/workflow/spike-mxml-gen.md`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::env;
use std::fs;
use std::path::PathBuf;

use flex_mxml::r#gen::PackageClassCheck;
use flex_mxml::{GenOptions, parse_and_generate};

mod gen_support;

use self::gen_support::GoldenModel;

/// Package dir at run time (`CARGO_MANIFEST_DIR` is set by cargo
/// test/nextest; never bake it at compile time — FLEX-262).
/// Fallback for direct binary execution: nearest cwd ancestor
/// holding a `Cargo.toml`.
fn manifest_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        return PathBuf::from(dir);
    }
    let mut dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    loop {
        if dir.join("Cargo.toml").is_file() {
            return dir;
        }
        assert!(
            dir.pop(),
            "CARGO_MANIFEST_DIR unset and no Cargo.toml above cwd; run via cargo test/nextest"
        );
    }
}

fn workspace_root() -> PathBuf {
    manifest_dir()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn fixture_path(name: &str) -> PathBuf {
    manifest_dir()
        .join("tests")
        .join("fixtures")
        .join(format!("{name}.mxml"))
}

fn gen_snapshot_path(name: &str) -> PathBuf {
    manifest_dir()
        .join("tests")
        .join("snapshots")
        .join("gen")
        .join(format!("{name}.as"))
}

fn blessed_snapshot_path(name: &str) -> PathBuf {
    manifest_dir()
        .join("tests")
        .join("snapshots")
        .join("gen")
        .join("blessed")
        .join(format!("{name}.as"))
}

fn sdk_src_dir() -> PathBuf {
    match env::var("FLEX_SDK_SRC") {
        Ok(p) => PathBuf::from(p),
        Err(_) => workspace_root().join("apache-flex-sdk-4.16.1-src"),
    }
}

/// One `tests/corpus.tsv` row: (name, kind, sdk-relative src, flags).
fn corpus_rows() -> Vec<(String, String, String, String)> {
    let tsv = fs::read_to_string(workspace_root().join("tests").join("corpus.tsv")).unwrap();
    let mut rows = Vec::new();
    for line in tsv.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        assert!(cols.len() == 4 || cols.len() == 5, "bad corpus row: {line}");
        rows.push((
            cols[0].to_string(),
            cols[2].to_string(),
            cols[3].to_string(),
            cols.get(4).copied().unwrap_or("").to_string(),
        ));
    }
    rows
}

/// Package-class resolvability for `pkg:<dir>` / `sib:<glob>=<dest>`
/// / plain `sib:<file>` corpus flags (`None` without one): class
/// `<pkg>.<Simple>` is provided iff the staged sibling file sits
/// beside the case source in the SDK tree — the same siblings
/// `tests/collect_blessed.sh` stages.
fn package_check(src: &str, flags: &str) -> Option<PackageClassCheck> {
    let mut pkgs: Vec<(String, PathBuf, &'static str)> = Vec::new();
    let src_dir = sdk_src_dir().join(src).parent()?.to_path_buf();
    // Staged directory of the main source (under `root:`), for the
    // plain-`sib:` packages below.
    let root_prefix = flags.split(',').find_map(|flag| flag.strip_prefix("root:"));
    let staged_rel = match root_prefix {
        Some(root) => src
            .strip_prefix(root)
            .unwrap_or(src)
            .trim_start_matches('/'),
        None => src,
    };
    let staged_dir = staged_rel.rsplit_once('/').map_or("", |(dir, _)| dir);
    for flag in flags.split(',') {
        if let Some(dir) = flag.strip_prefix("pkg:") {
            pkgs.push((dir.replace('/', "."), src_dir.clone(), ".fxg"));
        }
        // Plain `sib:<file>` (no dest override): the sibling stages
        // at its source-relative path beside the main source, so its
        // package is the staged sibling directory (lexically
        // normalized, `../normal/X.mxml` included).
        if let Some(glob) = flag.strip_prefix("sib:")
            && !glob.contains('=')
            && !glob.contains('*')
        {
            let ext: &'static str = {
                let found = std::path::Path::new(glob)
                    .extension()
                    .map(|ext| ext.to_string_lossy().into_owned());
                match found.as_deref() {
                    Some(ext) if ext.eq_ignore_ascii_case("mxml") => ".mxml",
                    Some(ext) if ext.eq_ignore_ascii_case("as") => ".as",
                    Some(ext) if ext.eq_ignore_ascii_case("fxg") => ".fxg",
                    _ => continue,
                }
            };
            let glob_dir = glob.rsplit_once('/').map_or("", |(dir, _)| dir);
            let mut segs: Vec<&str> = Vec::new();
            for seg in staged_dir.split('/').chain(glob_dir.split('/')) {
                match seg {
                    "" | "." => {}
                    ".." => {
                        let _ = segs.pop();
                    }
                    seg => segs.push(seg),
                }
            }
            pkgs.push((segs.join("."), src_dir.join(glob_dir), ext));
        }
        if let Some((glob, dest)) = flag.strip_prefix("sib:").and_then(|s| s.split_once('=')) {
            let (glob_dir, ext) = match glob.rsplit_once('/') {
                Some((dir, pat)) => (
                    dir.to_string(),
                    pat.strip_prefix('*').unwrap_or(pat).to_string(),
                ),
                None => (String::new(), glob.trim_start_matches('*').to_string()),
            };
            let ext: &'static str = if ext == ".as" { ".as" } else { ".fxg" };
            pkgs.push((dest.replace('/', "."), src_dir.join(glob_dir), ext));
        }
    }
    if pkgs.is_empty() {
        return None;
    }
    Some(PackageClassCheck::new(move |class: &str| {
        pkgs.iter().any(|(pkg, dir, ext)| {
            class
                .strip_prefix(&format!("{pkg}."))
                .is_some_and(|simple| {
                    !simple.contains('.') && dir.join(format!("{simple}{ext}")).is_file()
                })
        })
    }))
}

/// `blessed_exit` from `tests/blessed/cases/<name>/spec.json` (scan for
/// the integer; the file is machine-generated JSON).
fn blessed_exit(name: &str) -> i32 {
    let spec = fs::read_to_string(
        workspace_root()
            .join("tests")
            .join("blessed")
            .join("cases")
            .join(name)
            .join("spec.json"),
    )
    .unwrap_or_else(|_| panic!("missing spec.json for {name}"));
    let key = "\"blessed_exit\":";
    let start = spec
        .find(key)
        .unwrap_or_else(|| panic!("no blessed_exit in {name}"));
    let rest = spec[start + key.len()..].trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != '-')
        .unwrap_or(rest.len());
    rest[..end].parse().unwrap()
}

fn class_name_for(src: &str) -> String {
    let stem = src.rsplit('/').next().unwrap_or(src);
    stem.strip_suffix(".mxml").unwrap_or(stem).to_string()
}

fn test_opts(package: &str, class: &str) -> GenOptions {
    // The generated header is deterministic (no timestamp), so
    // snapshots need no volatile-line pinning.
    let mut opts = GenOptions::new(package, class);
    opts.component_model = Some(std::sync::Arc::new(GoldenModel));
    opts
}

fn check_snapshot(source: &str, opts: &GenOptions, snap: &PathBuf, label: &str) {
    let generated = parse_and_generate(source, opts)
        .unwrap_or_else(|e| panic!("{label} must generate: {e}"))
        .code;
    if env::var("BLESS").is_ok() {
        fs::create_dir_all(snap.parent().unwrap()).unwrap();
        fs::write(snap, &generated).unwrap();
        return;
    }
    let blessed = fs::read_to_string(snap)
        .unwrap_or_else(|_| panic!("missing snapshot for {label}; run with BLESS=1"));
    assert_eq!(generated, blessed, "AS3 diff for {label}");
}

const FIXTURES: &[(&str, &str, &str)] = &[
    ("01_app_shell", "", "AppShell"),
    ("02_script_style", "", "ScriptStyle"),
    ("03_declarations_array", "", "DeclarationsArray"),
    ("04_states", "", "States"),
    ("05_service_binding", "", "ServiceBinding"),
    ("06_bindings", "", "Bindings"),
    ("07_style", "", "Style"),
    ("08_module", "", "MyModule"),
    ("09_states_full", "", "StatesFull"),
    ("10_declarations", "", "DeclarationsEdge"),
    ("11_paren_text", "", "ParenText"),
];

#[test]
fn air_compiles_seed_air_only_imports() {
    // `InterfaceCompiler.java:742,760`: compiling against airglobal
    // adds the five AIR-only implicit imports to both generated
    // classes; Flash compiles keep the base seed list untouched.
    const SRC: &str = r#"<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark"><s:Label text="x"/></s:Application>"#;
    let air_seeds = [
        "import flash.data.*;",
        "import flash.desktop.*;",
        "import flash.filesystem.*;",
        "import flash.html.*;",
        "import flash.html.script.*;",
    ];
    let base = test_opts("", "AppShell");
    let flash_code = parse_and_generate(SRC, &base)
        .expect("flash generates")
        .code;
    for seed in air_seeds {
        assert!(!flash_code.contains(seed), "flash code has {seed}");
    }
    let air = test_opts("", "AppShell").with_compiling_for_air(true);
    let air_code = parse_and_generate(SRC, &air).expect("air generates").code;
    for seed in air_seeds {
        assert!(air_code.contains(seed), "air code missing {seed}");
    }
    let doc = flex_mxml::parser::parse(SRC).expect("parses");
    let iface = flex_mxml::generate_interface(&doc, &air).expect("air interface generates");
    for seed in air_seeds {
        assert!(iface.contains(seed), "air interface missing {seed}");
    }
}

#[test]
fn fixture_goldens() {
    for (name, package, class) in FIXTURES {
        let source = fs::read_to_string(fixture_path(name)).unwrap();
        let opts = test_opts(package, class);
        check_snapshot(&source, &opts, &gen_snapshot_path(name), name);
    }
}

#[test]
fn blessed_corpus_goldens() {
    let probe = env::var("PROBE").is_ok();
    let bless = env::var("BLESS").is_ok();
    let mut ok = Vec::new();
    let mut err = Vec::new();
    for (name, kind, src, flags) in corpus_rows() {
        if kind != "mxml" {
            continue;
        }
        let path = sdk_src_dir().join(&src);
        let source = fs::read_to_string(&path).unwrap_or_else(|_| panic!("missing {src}"));
        let mut opts = test_opts("", &class_name_for(&src));
        if let Some(check) = package_check(&src, &flags) {
            opts = opts.with_package_classes(check);
        }
        match parse_and_generate(&source, &opts) {
            Ok(g) => {
                ok.push(name.clone());
                if !probe {
                    let snap = blessed_snapshot_path(&name);
                    if bless {
                        fs::create_dir_all(snap.parent().unwrap()).unwrap();
                        fs::write(&snap, &g.code).unwrap();
                    } else {
                        let exit = blessed_exit(&name);
                        assert!(
                            exit == 0,
                            "{name} generates but the reference rejects it (exit {exit}); \
                             fix gen or document the gap in spike-mxml-gen.md"
                        );
                        let blessed = fs::read_to_string(&snap).unwrap_or_else(|_| {
                            panic!("missing snapshot for {name}; run with BLESS=1")
                        });
                        assert_eq!(g.code, blessed, "AS3 diff for blessed {name}");
                    }
                }
            }
            Err(e) => {
                err.push(format!("{name}: {e}"));
                assert!(
                    probe || blessed_exit(&name) != 0,
                    "{name} compiles with the reference but our pipeline fails: {e}"
                );
            }
        }
    }
    if probe {
        println!("GEN-OK ({}):", ok.len());
        for n in &ok {
            println!("  ok  {n}");
        }
        println!("GEN-ERR ({}):", err.len());
        for e in &err {
            println!("  err {e}");
        }
    }
}

/// The 22 blessed rejections double as negative fixtures: everything
/// the reference rejects must fail parse or codegen — wrong file types,
/// prolog violations, unresolvable components/namespaces, or
/// out-of-subset language tags.
#[test]
fn blessed_rejections_are_negative() {
    let mut failures = Vec::new();
    for (name, _kind, src, flags) in corpus_rows() {
        if blessed_exit(&name) == 0 {
            continue;
        }
        let path = sdk_src_dir().join(&src);
        // Non-MXML inputs may not even exist as readable text; missing =
        // trivially negative.
        let Ok(source) = fs::read_to_string(&path) else {
            continue;
        };
        let mut opts = test_opts("", &class_name_for(&src));
        if let Some(check) = package_check(&src, &flags) {
            opts = opts.with_package_classes(check);
        }
        if parse_and_generate(&source, &opts).is_ok() {
            failures.push(name);
        }
    }
    assert!(
        failures.is_empty(),
        "these blessed rejections unexpectedly generate: {failures:?}"
    );
}
