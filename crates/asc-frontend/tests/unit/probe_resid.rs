//! Java probe adaptations for the resid slice: the
//! `use rounding` / `use precision` pragma forms
//! (`UseRoundingNode.java:32-68`, `UsePrecisionNode.java:30-45`,
//! `NumberUsage.java:29-45`) at the parser level. The numeric
//! usage state those nodes feed has no Rust equivalent — see
//! probe-adaptation.md.

use asc_frontend::ast::{PragmaArg, PragmaItem, Stmt};
use asc_frontend::parser::parse;

fn parse_single_pragma(src: &str) -> PragmaItem {
    let p = parse(src).unwrap_or_else(|e| panic!("{src} parses: {e:?}"));
    assert_eq!(p.statements.len(), 1, "{src}");
    let Stmt::UsePragma(items) = &p.statements[0] else {
        panic!("expected use pragma for {src}");
    };
    assert_eq!(items.len(), 1, "{src}");
    items[0].clone()
}

/// Java `UseRoundingNode` recognizes exactly the seven
/// `NumberUsage.roundingModeName` literals (`CEILING, UP,
/// HALF_UP, HALF_EVEN, HALF_DOWN, DOWN, FLOOR`,
/// `NumberUsage.java:44-46`; ctor switches at
/// `UseRoundingNode.java:38-63`). Each parses as the rounding
/// pragma's identifier argument; an unrecognized mode name is
/// also accepted by the Java constructor (leaving the
/// HALF_EVEN default, :36) and by the Rust parser (which stores
/// the name verbatim — the mode mapping itself is recorded as a
/// gap in probe-adaptation.md).
#[test]
fn use_rounding_mode_names_parse_as_pragma_idents() {
    for mode in [
        "CEILING",
        "UP",
        "HALF_UP",
        "HALF_EVEN",
        "HALF_DOWN",
        "DOWN",
        "FLOOR",
        "OTHER",
    ] {
        let item = parse_single_pragma(&format!("use rounding {mode};"));
        assert_eq!(item.name, "rounding", "{mode}");
        assert!(
            matches!(&item.arg, Some(PragmaArg::Ident(id)) if id == mode),
            "{mode}: {:?}",
            item.arg
        );
    }
}

/// Java `UsePrecisionNode` takes the literal number argument
/// (default 34 until proven otherwise, `UsePrecisionNode.java:
/// 36-42`). The Rust parser keeps the raw number text on the
/// precision pragma item.
#[test]
fn use_precision_number_argument_parses() {
    for digits in ["0", "16", "34"] {
        let item = parse_single_pragma(&format!("use precision {digits};"));
        assert_eq!(item.name, "precision", "{digits}");
        assert!(
            matches!(&item.arg, Some(PragmaArg::Number(n)) if n == digits),
            "{digits}: {:?}",
            item.arg
        );
    }
}
