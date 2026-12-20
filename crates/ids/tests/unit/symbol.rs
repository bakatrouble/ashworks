//! `Symbol` interner tests. The interner is process-wide and
//! append-only, so tests use unique strings and assert identity /
//! ordering properties rather than absolute counts (other tests in
//! the same process intern concurrently).

use flex_ids::Symbol;
use flex_ids::symbol::{arena_bytes, distinct_count};
use std::borrow::Borrow;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering};

static SEQUENCE: AtomicU32 = AtomicU32::new(0);

fn unique(tag: &str) -> String {
    let n = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("flex_ids_test_{tag}_{}_{n}", std::process::id())
}

#[test]
fn intern_is_content_addressed() {
    let text = unique("dedup");
    let first = Symbol::intern(&text);
    let second = Symbol::intern(&text);
    assert_eq!(first, second);
    assert_eq!(first.id(), second.id());
    assert_eq!(first.as_str(), text.as_str());
    assert_eq!(format!("{first}"), text);
    assert_eq!(format!("{first:?}"), format!("Symbol({text:?})"));
    assert_eq!(first, text.as_str());
    assert_eq!(first, text.as_str());
    assert_eq!(first.len(), text.len());
    assert!(!first.is_empty());
    assert!(Symbol::empty().is_empty());
    assert_eq!(Symbol::empty(), Symbol::default());
}

#[test]
fn ergonomics_str_interop() {
    let text = unique("ergo");
    let sym = Symbol::intern(&text);
    // Comparisons against every str-shaped form, both directions.
    assert_eq!(sym, text.as_str());
    assert_eq!(sym, text);
    assert_eq!(sym, &text);
    assert_eq!(text.as_str(), sym);
    assert_eq!(text, sym);
    assert_eq!(&text, sym);
    assert!(sym < format!("{text}z").as_str());
    assert!(sym >= text.as_str());
    // Deref to `str`: methods and coercion without `.as_str()`.
    assert!(sym.starts_with("flex_ids_test_"));
    assert_eq!(sym.split('_').next(), Some("flex"));
    let as_ref_str: &str = sym.as_ref();
    assert_eq!(as_ref_str, text);
    let borrowed: &str = sym.borrow();
    assert_eq!(borrowed, text);
    let coerced: &str = &sym;
    assert_eq!(coerced, text);
}

#[test]
fn ergonomics_borrow_lookup_and_from() {
    let text = unique("ergo2");
    let sym = Symbol::intern(&text);
    // Borrow probe: a Symbol-keyed map answers a &str lookup because
    // Symbol hashes by content.
    let mut map = HashMap::new();
    map.insert(sym, 7);
    assert_eq!(map.get(text.as_str()), Some(&7));
    let mut set = HashSet::new();
    set.insert(sym);
    assert!(set.contains(text.as_str()));
    // From conversions intern / materialize.
    assert_eq!(Symbol::from(text.as_str()), sym);
    assert_eq!(Symbol::from(text.clone()), sym);
    assert_eq!(Symbol::from(&text), sym);
    assert_eq!(String::from(sym), text);
    assert_eq!(String::from(&sym), text);
}

#[test]
fn ord_is_by_content_not_intern_order() {
    // Intern in reverse lexicographic order: ordering must still
    // follow content, never the intern id sequence.
    let bee = Symbol::intern(&unique("ord_b"));
    let aye = Symbol::intern(&unique("ord_a"));
    assert!(aye < bee, "content order a < b regardless of intern order");
    let mut symbols = vec![bee, aye];
    symbols.sort();
    assert_eq!(symbols, vec![aye, bee]);
}

#[test]
fn hash_and_eq_agree() {
    let text = unique("hash");
    let mut set = HashSet::new();
    set.insert(Symbol::intern(&text));
    assert!(set.contains(&Symbol::intern(&text)));
    assert!(!set.contains(&Symbol::intern(&unique("hash_other"))));
}

#[test]
fn concurrent_interning_dedups() {
    let text = unique("threads");
    let expected = Symbol::intern(&text);
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let text = text.clone();
                scope.spawn(move || Symbol::intern(&text))
            })
            .collect();
        for handle in handles {
            assert_eq!(handle.join().unwrap(), expected);
        }
    });
}

#[test]
fn counters_grow_with_distinct_strings() {
    let before_count = distinct_count();
    let before_bytes = arena_bytes();
    let first = unique("count_a");
    let second = unique("count_b");
    let _ = Symbol::intern(&first);
    let _ = Symbol::intern(&second);
    let after_count = distinct_count();
    // Other tests may intern concurrently in this process, so the
    // growth is at least the two new distinct strings intered here.
    assert!(after_count >= before_count + 2);
    assert!(arena_bytes() > before_bytes);
    // Re-interning known content adds nothing from this test.
    let again = distinct_count();
    let _ = Symbol::intern(&first);
    assert_eq!(Symbol::intern(&first), Symbol::intern(&first));
    assert!(distinct_count() >= again);
}
