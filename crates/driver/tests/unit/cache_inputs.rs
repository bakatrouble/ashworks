//! cache-input regressions: inputs `generate` reads
//! beyond the host source text must carry the cache key —
//! recursively included files, spaced/positional embed files,
//! parse1-captured assets, source-path probes, and namespace
//! manifests. Every scenario asserts cached == clean + warm hit.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;

use ash_as3::adapters::CssAdapter;
use ash_driver::{Driver, NullBenchmark};
use ash_resolve::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, NamespaceManifests, NoPreLink,
    Source, SourcePath, SubCompiler, SymbolTable, UnitAsset, UnitImage, mime,
};
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

/// Quoted literals after each `key` occurrence (naive test-side
/// mirror of the real scanners' extraction).
fn literals_after(text: &str, key: &str) -> Vec<String> {
    text.split(key)
        .skip(1)
        .filter_map(|rest| {
            let open = rest.find(['"', '\''])?;
            if open > 32 {
                return None;
            }
            let quote = rest.as_bytes()[open] as char;
            rest[open + 1..].split(quote).next().map(str::to_string)
        })
        .collect()
}

fn append_includes(base: &Path, text: &str, depth: usize, out: &mut String) {
    if depth > 16 {
        return;
    }
    for literal in literals_after(text, "include") {
        let path = base.join(&literal);
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        out.push_str(&content);
        let child = path.parent().unwrap_or(base);
        append_includes(child, &content, depth + 1, out);
    }
}

struct Fake {
    log: Arc<Mutex<Vec<String>>>,
    asset_bytes: Arc<Mutex<String>>,
    probe_dirs: Arc<Mutex<Vec<String>>>,
}

impl SubCompiler for Fake {
    fn name(&self) -> &'static str {
        "fake-cache-inputs"
    }

    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }

    fn is_supported(&self, mime: &str) -> bool {
        mime == mime::AS
    }

    fn preprocess(&self, _source: &Source) -> Result<(), CompileError> {
        Ok(())
    }

    fn parse1(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        let text = source.load_text().unwrap_or_default();
        for line in text.lines() {
            if let Some(qname) = line.strip_prefix("asset ") {
                let bytes = self.asset_bytes.lock().unwrap().as_bytes().to_vec();
                unit.assets.assets.push(UnitAsset {
                    class_name: ash_ids::QName::parse_any(qname.trim()),
                    mime: "image/png".to_string(),
                    bytes: bytes.clone(),
                    images: vec![UnitImage {
                        source: PathBuf::from("img.png"),
                        bytes,
                    }],
                });
            }
        }
        Ok(())
    }

    fn parse2(&self, _source: &Source, _unit: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }

    fn analyze(
        &self,
        _source: &Source,
        _pass: u8,
        _unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }

    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        self.log.lock().unwrap().push(source.name.clone());
        let text = source.load_text().unwrap_or_default();
        let base = source
            .file_path
            .as_deref()
            .and_then(Path::parent)
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        let mut out = text.clone();
        append_includes(&base, &text, 0, &mut out);
        let embed_files: Vec<String> = literals_after(&text, "source")
            .into_iter()
            .chain(literals_after(&text, "@Embed("))
            .collect();
        for literal in embed_files {
            if let Ok(bytes) = std::fs::read(base.join(&literal)) {
                out.push_str(&String::from_utf8_lossy(&bytes));
            }
        }
        for asset in &unit.assets.assets {
            out.push_str(&String::from_utf8_lossy(&asset.bytes));
            for image in &asset.images {
                out.push_str(&String::from_utf8_lossy(&image.bytes));
            }
        }
        let probe = SourcePath::from_directories(self.probe_dirs.lock().unwrap().clone(), false);
        if let Some(start) = text.find("<fxg:") {
            let local = text[start + 5..]
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .next()
                .unwrap_or("");
            let uri = literals_after(&text, "xmlns:fxg=")
                .into_iter()
                .next()
                .unwrap_or_default();
            let package = uri.strip_suffix(".*").unwrap_or(&uri);
            let qname = format!("{package}.{local}");
            let found = matches!(probe.find_file(&qname), Ok(Some(_)));
            let _ = write!(out, "|pkg={qname}:{found}");
        }
        for literal in literals_after(&text, "itemRenderer") {
            match probe.find_file(&literal).ok().flatten() {
                Some(file) => {
                    out.push_str(&std::fs::read_to_string(file).unwrap_or_default());
                }
                None => out.push_str("|rend=absent"),
            }
        }
        unit.generated.set_bytes(out.into_bytes());
        unit.generated.set_text("generated".to_string());
        Ok(())
    }

    fn postprocess(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        if unit.generated.bytes().is_none() {
            return Err(CompileError::SubCompilerFailed {
                stage: ash_resolve::Stage::Postprocess,
                source: source.name.clone(),
                message: "no bytes".to_string(),
                kind: ash_resolve::SubCompilerFailureKind::Other,
                records: Vec::new(),
            });
        }
        Ok(())
    }
}

struct Outcome {
    bytes: Vec<u8>,
    calls: usize,
}

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("flex-cache-in-{name}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch");
        Self { dir }
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.dir.join(rel);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(&path, text).expect("write fixture file");
    }

    fn cache_dir(&self) -> PathBuf {
        self.dir.join("cache")
    }

    fn run(&self, cache: Option<&Path>, asset: &str, probe_dirs: &[String]) -> Outcome {
        let log = Arc::new(Mutex::new(Vec::new()));
        let fake = Fake {
            log: Arc::clone(&log),
            asset_bytes: Arc::new(Mutex::new(asset.to_string())),
            probe_dirs: Arc::new(Mutex::new(probe_dirs.to_vec())),
        };
        let config = CompileConfig {
            incremental_cache_dir: cache.map(Path::to_path_buf),
            incremental_source_path: probe_dirs.iter().map(PathBuf::from).collect(),
            ..CompileConfig::default()
        };
        let mut bench = NullBenchmark;
        let mut driver = Driver::new(config, vec![&fake as &dyn SubCompiler], &mut bench);
        let mut symbols = SymbolTable::default();
        let mut pre = NoPreLink;
        let root = self.dir.join("Main.as");
        let link = driver
            .compile(vec![Source::file(root, mime::AS)], &mut symbols, &mut pre)
            .expect("compile");
        Outcome {
            bytes: link.units[0].generated.bytes().expect("bytes").to_vec(),
            calls: log.lock().unwrap().len(),
        }
    }
}

fn contains(bytes: &[u8], needle: &str) -> bool {
    bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
}

/// One changed input alone: the warm run must regenerate
/// exactly this unit, carry the new marker, and equal clean.
fn assert_phase(fx: &Fixture, cache: &Path, asset: &str, marker: &str) {
    let run = fx.run(Some(cache), asset, &[]);
    assert_eq!(run.calls, 1);
    assert!(contains(&run.bytes, marker));
    assert_eq!(run.bytes, fx.run(None, asset, &[]).bytes);
}

#[test]
fn referenced_files_change_the_key() {
    // Nested include (second level beside the including file),
    // a spaced `source =` embed file, and a positional
    // `@Embed('…')` file — each change alone must miss.
    let fx = Fixture::new("refs");
    let cache = fx.cache_dir();
    fx.write(
        "Main.as",
        "include \"sub/one.as\";\n[Embed(source = \"data.txt\")]\n@Embed('img.png')\nasset pkg.Widget\nbody\n",
    );
    fx.write("sub/one.as", "include \"two.as\";\nONE\n");
    fx.write("sub/two.as", "TWO-v1\n");
    fx.write("data.txt", "DATA-v1\n");
    fx.write("img.png", "IMG-v1\n");

    let cold = fx.run(Some(&cache), "", &[]);
    assert_eq!(cold.calls, 1);
    assert!(contains(&cold.bytes, "TWO-v1"));
    let warm = fx.run(Some(&cache), "", &[]);
    assert_eq!(warm.calls, 0, "unchanged inputs hit");
    assert_eq!(warm.bytes, cold.bytes);

    // Each phase changes exactly one input class and must miss,
    // match a clean compile, and re-warm: second-level include,
    // spaced `source=`, positional `@Embed(…)`, then parse1
    // asset payloads (the `asset` knob bytes in `unit.assets`).
    fx.write("sub/two.as", "TWO-v2\n");
    assert_phase(&fx, &cache, "", "TWO-v2");
    fx.write("data.txt", "DATA-v2\n");
    assert_phase(&fx, &cache, "", "DATA-v2");
    fx.write("img.png", "IMG-v2\n");
    assert_phase(&fx, &cache, "", "IMG-v2");
    assert_phase(&fx, &cache, "IMG-asset-v1", "IMG-asset-v1");
    assert_eq!(fx.run(Some(&cache), "IMG-asset-v1", &[]).calls, 0);
}

#[test]
fn source_path_probes_change_the_key() {
    // Existence of a package-form class and the bytes of a named
    // renderer document are `generate` inputs over the probe path.
    let fx = Fixture::new("probe");
    let cache = fx.cache_dir();
    let src = fx.dir.join("src");
    std::fs::create_dir_all(&src).expect("src");
    let dirs = vec![src.to_string_lossy().into_owned()];
    fx.write(
        "Main.as",
        "<fx:Application xmlns:fxg=\"fxg.views.*\" itemRenderer=\"renderers.ItemRend\">\n<fxg:x0/>\n",
    );
    let cold = fx.run(Some(&cache), "", &dirs);
    assert_eq!(cold.calls, 1);
    assert!(contains(&cold.bytes, "pkg=fxg.views.x0:false"));
    assert_eq!(fx.run(Some(&cache), "", &dirs).calls, 0, "unchanged hits");

    fx.write("src/fxg/views/x0.fxg", "<Graphic/>\n");
    let appeared = fx.run(Some(&cache), "", &dirs);
    assert_eq!(appeared.calls, 1, "package-class appearance regenerates");
    assert!(contains(&appeared.bytes, "pkg=fxg.views.x0:true"));
    assert_eq!(appeared.bytes, fx.run(None, "", &dirs).bytes);

    fx.write("src/renderers/ItemRend.mxml", "REND-v1\n");
    let renderer = fx.run(Some(&cache), "", &dirs);
    assert_eq!(renderer.calls, 1, "named-renderer appearance regenerates");
    assert!(contains(&renderer.bytes, "REND-v1"));

    fx.write("src/renderers/ItemRend.mxml", "REND-v2\n");
    let edited = fx.run(Some(&cache), "", &dirs);
    assert_eq!(edited.calls, 1, "named-renderer edit regenerates");
    assert!(contains(&edited.bytes, "REND-v2"));
    assert_eq!(edited.bytes, fx.run(None, "", &dirs).bytes);
    assert_eq!(fx.run(Some(&cache), "", &dirs).calls, 0, "re-warm hits");
}

#[test]
fn manifest_fingerprint_keys_css_generate() {
    // The caller seam: mxmlc folds `manifests.fingerprint()` into
    // `incremental_options` (cache_wire.rs); here the same string
    // drives the key directly against the real CssAdapter.
    let fx = Fixture::new("manifest");
    let cache = fx.cache_dir();
    let load = |name: &str, class: &str| {
        let file = fx.dir.join(name);
        std::fs::write(
            &file,
            format!(
                "<componentPackage><component id=\"Button\" class=\"{class}\"/></componentPackage>"
            ),
        )
        .expect("write manifest");
        let mut manifests = NamespaceManifests::empty();
        manifests.load(&[("library://ns.adobe.com/flex/spark".to_string(), file)]);
        manifests
    };
    let run_css = |manifests: &NamespaceManifests, cache: Option<&Path>| {
        let css = CssAdapter::new().with_manifests(manifests.clone());
        let config = CompileConfig {
            incremental_cache_dir: cache.map(Path::to_path_buf),
            incremental_options: manifests.fingerprint(),
            ..CompileConfig::default()
        };
        let mut bench = NullBenchmark;
        let mut driver = Driver::new(config, vec![&css as &dyn SubCompiler], &mut bench);
        let mut symbols = SymbolTable::default();
        let mut pre = NoPreLink;
        let roots = vec![Source::inline(
            "Main.css",
            mime::CSS,
            "@namespace s \"library://ns.adobe.com/flex/spark\";\ns|Button { color: blue; }",
        )];
        let link = driver
            .compile(roots, &mut symbols, &mut pre)
            .expect("compile");
        let unit = &link.units[0];
        (
            unit.generated
                .text()
                .map(str::to_string)
                .expect("generated text"),
            driver.cache_stats(),
        )
    };
    let a = load("a.xml", "spark.components.Button");
    let b = load("b.xml", "other.Button");
    assert_ne!(a.fingerprint(), b.fingerprint());

    let (text_a, _) = run_css(&a, Some(&cache));
    assert!(text_a.contains("spark.components.Button"), "{text_a}");
    let (warm_a, stats_a) = run_css(&a, Some(&cache));
    assert_eq!(stats_a.expect("cache on").hits, 1);
    assert_eq!(warm_a, text_a);

    let (text_b, stats_b) = run_css(&b, Some(&cache));
    assert_eq!(stats_b.expect("cache on").hits, 0, "manifest remap misses");
    assert!(text_b.contains("other.Button"), "{text_b}");
    assert_ne!(text_b, text_a);
    let (clean_b, _) = run_css(&b, None);
    assert_eq!(text_b, clean_b, "cached == clean");
}
