//! Parse-cache timing probe (split from `cache_parse` for the
//! 400-line layout cap).

use super::cache_parse::scratch;
use flex_as3::adapters::AscAdapter;
use flex_driver::{Driver, NullBenchmark};
use flex_resolve::{CompileConfig, NoPreLink, Source, SourcePath, SubCompiler, SymbolTable, mime};
use std::path::{Path, PathBuf};

#[test]
fn timing_note_real_asc_parse_share() {
    // Printed, not asserted: cold (parse+analyze+generate) vs
    // warm (analyze+generate only) wall time on a synthetic
    // many-unit project through the real AscAdapter.
    let dir = scratch("timing");
    let src = dir.join("src");
    std::fs::create_dir_all(&src).expect("src");
    let mut roots: Vec<PathBuf> = Vec::new();
    for i in 0..48 {
        let methods: Vec<String> = (0..40)
            .map(|m| format!("public function m{m}():String {{ return \"v{i}-{m}\"; }}"))
            .collect();
        let text = format!(
            "package gen {{\npublic class C{i} {{\n{}\n}}\n}}\n",
            methods.join("\n")
        );
        let file = src.join(format!("C{i}.as"));
        std::fs::write(&file, text).expect("write unit");
        roots.push(file);
    }
    let run = |cache: Option<&Path>| {
        let asc = AscAdapter::new().with_source_path(SourcePath::from_directories(
            vec![src.to_string_lossy().into_owned()],
            false,
        ));
        let config = CompileConfig {
            incremental_cache_dir: cache.map(Path::to_path_buf),
            ..CompileConfig::default()
        };
        let mut bench = NullBenchmark;
        let mut driver = Driver::new(config, vec![&asc as &dyn SubCompiler], &mut bench);
        let mut symbols = SymbolTable::default();
        let mut pre = NoPreLink;
        let sources: Vec<Source> = roots
            .iter()
            .cloned()
            .map(|f| Source::file(f, mime::AS))
            .collect();
        let start = std::time::Instant::now();
        let link = driver
            .compile(sources, &mut symbols, &mut pre)
            .expect("compile");
        let elapsed = start.elapsed();
        let bytes: Vec<Vec<u8>> = link
            .units
            .iter()
            .map(|u| u.generated.bytes().expect("bytes").to_vec())
            .collect();
        (elapsed, bytes, driver.cache_stats())
    };
    let cache = dir.join("cache");
    let (cold_t, cold_bytes, cold_stats) = run(Some(&cache));
    let (warm_t, warm_bytes, warm_stats) = run(Some(&cache));
    assert_eq!(warm_bytes, cold_bytes, "warm ABC == cold ABC");
    assert_eq!(warm_stats.expect("cache on").parse_hits, 48);
    assert_eq!(cold_stats.expect("cache on").parse_stores, 48);
    // Parse-only share: drop the generate entries so this run
    // skips parse1+parse2 but still generates live.
    std::fs::remove_dir_all(cache.join("entries")).expect("drop generate entries");
    let (parse_only_t, parse_only_bytes, parse_only_stats) = run(Some(&cache));
    assert_eq!(parse_only_bytes, cold_bytes);
    assert_eq!(parse_only_stats.expect("cache on").parse_hits, 48);
    // Analyze share: drop analyzed entries so this run
    // skips parse+generate but analyzes live.
    for entry in std::fs::read_dir(cache.join("analyzed"))
        .expect("analyzed")
        .flatten()
    {
        std::fs::remove_file(entry.path()).expect("drop analyzed entry");
    }
    let (az_t, az_bytes, az_stats) = run(Some(&cache));
    assert_eq!(az_bytes, cold_bytes);
    let az_stats = az_stats.expect("cache on");
    assert_eq!(az_stats.parse_hits, 48);
    assert_eq!(az_stats.analyze_hits, 0);
    eprintln!(
        "parse-cache timing (48 ASC units): cold {cold_t:?} warm-all {warm_t:?} saved {:.1}% \
         (parse+analyze+generate); parse+analyze {parse_only_t:?} saved {:.1}% (generate live); \
         analyze-live {az_t:?} saved {:.1}% (analyze share ≈ {:.1}%)",
        100.0 * (1.0 - warm_t.as_secs_f64() / cold_t.as_secs_f64()),
        100.0 * (1.0 - parse_only_t.as_secs_f64() / cold_t.as_secs_f64()),
        100.0 * (1.0 - az_t.as_secs_f64() / cold_t.as_secs_f64()),
        100.0 * (az_t.as_secs_f64() - warm_t.as_secs_f64()) / cold_t.as_secs_f64()
    );
}
