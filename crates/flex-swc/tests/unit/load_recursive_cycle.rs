//! Regression: `SwcCache::load_recursive` over a tree containing a
//! cyclic directory symlink must terminate with each real `.swc`
//! exactly once (canonical-directory dedup; see `cache.rs`).

use std::collections::BTreeSet;
use std::path::PathBuf;

use flex_swc::SwcCache;

use super::support::fixture_swc;

const CATALOG: &str = "<swc><versions><swc version=\"1.2\" /></versions>\
     <libraries><library path=\"library.swf\">\
     <script name=\"a/B\" mod=\"100\"><def id=\"a.B\" /></script>\
     </library></libraries></swc>";

#[cfg(unix)]
#[test]
fn load_recursive_cyclic_symlink_terminates_once() {
    let root = std::env::temp_dir().join(format!("flex_swc_loadrecursive_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let a = root.join("a");
    let b = root.join("b");
    std::fs::create_dir_all(&a).expect("dir a");
    std::fs::create_dir_all(&b).expect("dir b");
    let bytes = fixture_swc(CATALOG, true);
    let x = a.join("x.swc");
    let y = b.join("y.swc");
    std::fs::write(&x, &bytes).expect("write x");
    std::fs::write(&y, &bytes).expect("write y");
    std::fs::write(b.join("z-generated.swc"), &bytes).expect("write generated");
    // Incident shapes: a/loop -> a, a/rootlink -> root, alias -> b.
    std::os::unix::fs::symlink(&a, a.join("loop")).expect("loop symlink");
    std::os::unix::fs::symlink(&root, a.join("rootlink")).expect("ancestor symlink");
    std::os::unix::fs::symlink(&b, root.join("alias")).expect("alias symlink");

    let mut cache = SwcCache::new();
    let locs = cache
        .load_recursive(&root)
        .expect("load_recursive over cyclic tree");

    assert_eq!(locs.len(), 2, "each real swc exactly once: {locs:?}");
    let mut sorted = locs.clone();
    sorted.sort();
    assert_eq!(locs, sorted, "recursive locations are sorted");
    let canonical: BTreeSet<PathBuf> = locs
        .iter()
        .map(|l| PathBuf::from(l).canonicalize().expect("canonical location"))
        .collect();
    let expected: BTreeSet<PathBuf> = [&x, &y]
        .iter()
        .map(|p| p.canonicalize().expect("canonical"))
        .collect();
    assert_eq!(canonical, expected);
    assert_eq!(cache.len(), 2);

    let locs2 = cache.load_recursive(&root).expect("reload");
    assert_eq!(locs2, locs, "reload through cyclic tree is stable");
    let _ = std::fs::remove_dir_all(&root);
}
