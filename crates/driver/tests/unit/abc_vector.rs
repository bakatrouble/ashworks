//! `Vector` member-table regression (public API only).
//!
//! The player declares `__AS3__.vec.Vector` with zero traits — every real
//! member (`push`, `length`, …) lives on the `Vector$int`/`$uint`/`$double`
//!/`$object` specializations. `AbcMemberTables` folds those into the
//! generic view; without the fold every `Vector`-typed call (including the
//! generated SystemManager/loader) mis-reports `Call to a possibly
//! undefined method push through a reference with static type Vector`
//! and breaks valid compiles. Skips without `FLEX_HOME` (same precedent
//! as the `abc` real-framework merge gates).

use ash_asc_semantics::typed::ClassCatalog as _;
use ash_resolve::SymbolTable;
use ash_resolve::resolve::{AbcCache, AbcMemberTables};

fn player_table() -> Option<(SymbolTable, AbcCache)> {
    let flex_home = std::env::var("FLEX_HOME").unwrap_or_default();
    if flex_home.is_empty() {
        eprintln!("SKIP vector_member_fold: no FLEX_HOME");
        return None;
    }
    let player = format!("{flex_home}/frameworks/libs/player/11.1/playerglobal.swc");
    if !std::path::Path::new(&player).is_file() {
        eprintln!("SKIP vector_member_fold: {player} missing");
        return None;
    }
    let mut symbols = SymbolTable::default();
    // The driver seeds both the catalog (`:`) and dotted forms.
    for def in [
        "__AS3__.vec:Vector",
        "__AS3__.vec.Vector",
        "__AS3__.vec:Vector$int",
        "__AS3__.vec.Vector$int",
        "Object",
    ] {
        symbols.define_str(def, &player);
    }
    Some((symbols, AbcCache::new()))
}

#[test]
fn vector_view_carries_specialization_members() {
    let Some((symbols, cache)) = player_table() else {
        return;
    };
    let tables = AbcMemberTables::new(symbols.snapshot_arc(), &cache);
    let view = tables
        .resolve_class(None, "Vector")
        .expect("Vector resolves through the player catalog");
    for member in ["push", "pop", "length", "concat", "splice"] {
        assert!(
            view.members.iter().any(|m| m == member),
            "Vector view must carry `{member}` (got {:?})",
            view.members
        );
    }
}
