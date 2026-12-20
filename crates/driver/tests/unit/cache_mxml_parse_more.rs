//! MXML parsed-entry heal tests (split from `cache_mxml_parse`
//! for the 400-line layout cap).

use super::cache_mxml_parse::{APP_HEAD, run, scratch, write};
use flex_resolve::{Source, mime};

#[test]
fn corrupt_parsed_entry_heals_and_timing_note() {
    let dir = scratch("heal");
    let src = dir.join("src");
    std::fs::create_dir_all(&src).expect("src");
    let mut roots = Vec::new();
    for index in 0..8 {
        let app = src.join(format!("App{index}.mxml"));
        write(&app, &format!("{APP_HEAD}></s:Application>"));
        roots.push(Source::file(app, mime::MXML));
    }
    let cache = dir.join("cache");
    let cold =
        run(Some(&cache), std::slice::from_ref(&src), &[], roots.clone()).expect("cold compiles");
    let started = std::time::Instant::now();
    let warm =
        run(Some(&cache), std::slice::from_ref(&src), &[], roots.clone()).expect("warm compiles");
    let warm_elapsed = started.elapsed();
    assert_eq!(warm.parse_hits, 8, "all parse entries hit warm");
    assert_eq!(warm.units, cold.units, "warm == cold at scale");
    eprintln!("mxml parse timing (printed, not asserted): warm 8 units = {warm_elapsed:?}");

    // Corrupt every parsed entry: decode-fail must fall back to a
    // live parse and re-store (heal), outputs unchanged.
    let parsed_dir = cache.join("parsed");
    for entry in std::fs::read_dir(&parsed_dir)
        .expect("parsed dir")
        .flatten()
    {
        std::fs::write(entry.path(), b"garbage").expect("corrupt entry");
    }
    let healed =
        run(Some(&cache), std::slice::from_ref(&src), &[], roots).expect("healed compiles");
    assert_eq!(healed.parse_hits, 0, "corrupt entries miss");
    assert_eq!(healed.parse_stores, 8, "corrupt entries re-store");
    assert_eq!(healed.units, cold.units, "healed == cold");
}
