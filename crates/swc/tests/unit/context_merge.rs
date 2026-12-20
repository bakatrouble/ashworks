//! Compile-input context: newest-modtime merge, extern/include sets,
//! unknown-def errors, all through the public `SwcContext` entry points.

use flex_swc::{ContextError, Linkage, SwcContext};

use super::support::fixture_cache;

#[test]
fn newest_modtime_wins_regardless_of_order() {
    let (cache, low, high) = fixture_cache("newest");
    // Deliberately assign old SWC first AND second-run reversed.
    for assignments in [
        vec![
            (low.clone(), Linkage::Library),
            (high.clone(), Linkage::Library),
        ],
        vec![
            (high.clone(), Linkage::Library),
            (low.clone(), Linkage::Library),
        ],
    ] {
        let ctx = SwcContext::build(&cache, &assignments);
        let hit = ctx.lookup_def("a:B").unwrap();
        assert_eq!(hit.swc_location, high, "newest modtime must win");
        assert_eq!(hit.modtime, 200);
    }
}

#[test]
fn extern_and_include_sets() {
    let (cache, low, high) = fixture_cache("extern");
    let ctx = SwcContext::build(
        &cache,
        &[
            (low.clone(), Linkage::External),
            (high.clone(), Linkage::Rsl),
        ],
    );
    assert!(ctx.is_extern("a:B"));
    assert_eq!(ctx.linkage_of("a:B"), Some(Linkage::Rsl));
    assert!(ctx.externs().contains("a.B"));

    let ctx2 = SwcContext::build(
        &cache,
        &[
            (low.clone(), Linkage::Include),
            (high.clone(), Linkage::Library),
        ],
    );
    assert!(ctx2.includes().contains("a.B"));
    assert!(!ctx2.is_extern("a:B"));
}

#[test]
fn unknown_def_is_an_error() {
    let (cache, low, _) = fixture_cache("unknown");
    let ctx = SwcContext::build(&cache, &[(low, Linkage::Library)]);
    assert!(matches!(
        ctx.abc_for_def(&cache, "missing:Thing"),
        Err(ContextError::UnknownDef(_))
    ));
}
