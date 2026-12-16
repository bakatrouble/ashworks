//! Synthetic `Styles.getInheritingStyles` + `PreLink` union order
//! (`flex2/compiler/css/Styles.java:56-141`,
//! `flex2/tools/PreLink.java:983-1016,1762-1788`) and batch2 wave
//! append order (`flex2/compiler/CompilerAPI.java:413-425,446-588`).
//!
//! Style order is first-occurrence declaration order (per-unit
//! first declaration wins on inherit-flag conflicts, then a
//! first-occurrence union across units): the reference's
//! `HashMap(16)` / `HashSet` staging walks were incidental
//! ordering only, so the vectors below assert declaration order
//! (including the >12-entry cases), not bucket order.

use flex_compiler_core::prelink::flexinit_harvest::{accessibility_order, inheriting_style_order};
use flex_compiler_core::prelink::wave_order::{WaveDep, WaveUnit, wave_append_order};

fn dep(target: usize) -> WaveDep {
    WaveDep {
        target: Some(target),
        done: false,
    }
}

fn unit(inh: &[usize], types: &[usize], typeinfo_after: u8) -> WaveUnit {
    WaveUnit {
        inheritance: inh.iter().map(|&t| dep(t)).collect(),
        types: types.iter().map(|&t| dep(t)).collect(),
        typeinfo_after,
        ..WaveUnit::default()
    }
}

/// v05 essence: Main's inheritance chain (App -> Box -> Container ->
/// UIComponent) appends during parse1 waves, ahead of Main's
/// analyze2 type appends (Panel, Button) — so Container precedes
/// Button in `sources` order (`CompilerAPI.java:446-588,3261-3265`).
#[test]
fn wave_inheritance_chain_precedes_type_appends() {
    // 0 Main, 1 App, 2 Box, 3 Container, 4 UIComponent, 5 Panel, 6 Button
    let units = vec![
        unit(&[1], &[5, 6], 2),
        unit(&[2], &[], 1),
        unit(&[3], &[], 1),
        unit(&[4], &[], 1),
        unit(&[], &[], 1),
        unit(&[3], &[], 1),
        unit(&[3], &[4], 1),
    ];
    assert_eq!(wave_append_order(&[0], units), vec![0, 1, 2, 3, 4, 5, 6]);
}

/// A second seed reaching Container by inheritance in wave 2 jumps
/// it ahead of the Main chain's Box (`nextSource` readiness does not
/// delay parse1 appends).
#[test]
fn wave_second_seed_jumps_inheritance_chain() {
    // 0 Main, 1 Helper, 2 App, 3 Box, 4 Container, 5 UIComponent
    let units = vec![
        unit(&[2], &[], 2),
        unit(&[4], &[], 1),
        unit(&[3], &[], 1),
        unit(&[4], &[], 1),
        unit(&[5], &[], 1),
        unit(&[], &[], 1),
    ];
    let order = wave_append_order(&[0, 1], units);
    assert_eq!(order[..6], [0, 1, 2, 4, 3, 5]);
}

const RAW_V1: &[&[(&str, bool)]] = &[
    &[
        ("textDecoration", true),
        ("fontSize", true),
        ("kerning", true),
        ("skin", false),
    ],
    &[
        ("contentBackgroundColor", true),
        ("textRollOverColor", true),
        ("breakOpportunity", true),
    ],
];
// Declaration order (phase-out: formerly the JDK HashSet walk).
const EXPECTED_V1: &[&str] = &[
    "textDecoration",
    "fontSize",
    "kerning",
    "contentBackgroundColor",
    "textRollOverColor",
    "breakOpportunity",
];

/// First-occurrence declaration order across units (phase-out:
/// formerly derived from JDK HashSet bucket walks).
#[test]
fn styles_v1_declaration_order() {
    let units: Vec<Vec<(String, bool)>> = RAW_V1
        .iter()
        .map(|u| u.iter().map(|(n, i)| (n.to_string(), *i)).collect())
        .collect();
    let expected: Vec<String> = EXPECTED_V1.iter().map(ToString::to_string).collect();
    assert_eq!(inheriting_style_order(&units), expected);
}

const RAW_V2: &[&[(&str, bool)]] = &[&[
    ("s00", true),
    ("s01", true),
    ("s02", true),
    ("s03", true),
    ("noise3", false),
    ("s04", true),
    ("s05", true),
    ("s06", true),
    ("s07", true),
    ("noise7", false),
    ("s08", true),
    ("s09", true),
    ("s10", true),
    ("s11", true),
    ("noise11", false),
    ("s12", true),
    ("s13", true),
    ("s14", true),
    ("s15", true),
    ("noise15", false),
    ("s16", true),
    ("s17", true),
    ("s18", true),
    ("s19", true),
    ("noise19", false),
    ("textDecoration", true),
    ("contentBackgroundColor", true),
    ("fontLookup", true),
]];
const EXPECTED_V2: &[&str] = &[
    "s00",
    "s01",
    "s02",
    "s03",
    "s04",
    "s05",
    "s06",
    "s07",
    "s08",
    "s09",
    "s10",
    "s11",
    "s12",
    "s13",
    "s14",
    "s15",
    "s16",
    "s17",
    "s18",
    "s19",
    "textDecoration",
    "contentBackgroundColor",
    "fontLookup",
];

/// 23 inheriting + interleaved non-inheriting declarations:
/// non-inheriting entries drop out, the rest keep declaration
/// order.
#[test]
fn styles_v2_declaration_order() {
    let units: Vec<Vec<(String, bool)>> = RAW_V2
        .iter()
        .map(|u| u.iter().map(|(n, i)| (n.to_string(), *i)).collect())
        .collect();
    let expected: Vec<String> = EXPECTED_V2.iter().map(ToString::to_string).collect();
    assert_eq!(inheriting_style_order(&units), expected);
}

const RAW_V3: &[&[(&str, bool)]] = &[&[
    ("textDecoration", true),
    ("clearFloats", true),
    ("filler00", false),
    ("filler01", false),
    ("filler02", false),
    ("filler03", false),
    ("filler04", false),
    ("filler05", false),
    ("filler06", false),
    ("filler07", false),
    ("filler08", false),
    ("filler09", false),
    ("filler10", false),
    ("filler11", false),
    ("filler12", false),
    ("filler13", false),
    ("filler14", false),
    ("filler15", false),
    ("filler16", false),
    ("filler17", false),
    ("filler18", false),
    ("filler19", false),
    ("filler20", false),
    ("filler21", false),
    ("filler22", false),
    ("filler23", false),
    ("filler24", false),
    ("filler25", false),
    ("filler26", false),
    ("filler27", false),
    ("filler28", false),
    ("filler29", false),
    ("filler30", false),
    ("filler31", false),
    ("filler32", false),
    ("filler33", false),
    ("filler34", false),
    ("filler35", false),
    ("filler36", false),
    ("filler37", false),
    ("filler38", false),
    ("filler39", false),
    ("filler40", false),
    ("filler41", false),
    ("filler42", false),
    ("filler43", false),
    ("filler44", false),
    ("filler45", false),
    ("filler46", false),
    ("filler47", false),
    ("filler48", false),
    ("filler49", false),
    ("filler50", false),
    ("filler51", false),
    ("filler52", false),
    ("filler53", false),
    ("filler54", false),
    ("filler55", false),
    ("filler56", false),
    ("filler57", false),
    ("filler58", false),
    ("filler59", false),
]];
const EXPECTED_V3: &[&str] = &["textDecoration", "clearFloats"];

/// 60 filler declarations are non-inheriting and drop out; the
/// two inheriting styles keep declaration order.
#[test]
fn styles_v3_declaration_order() {
    let units: Vec<Vec<(String, bool)>> = RAW_V3
        .iter()
        .map(|u| u.iter().map(|(n, i)| (n.to_string(), *i)).collect())
        .collect();
    let expected: Vec<String> = EXPECTED_V3.iter().map(ToString::to_string).collect();
    assert_eq!(inheriting_style_order(&units), expected);
}

const RAW_V4: &[&[(&str, bool)]] = &[&[
    ("color", true),
    ("color", false),
    ("fontSize", true),
    ("borderColor", false),
    ("borderColor", true),
]];
const EXPECTED_V4: &[&str] = &["color", "fontSize"];

/// Inherit-flag conflicts are rejected (Styles.java:75-76):
/// the second `color` (inherit=no) and second `borderColor`
/// (inherit=yes) declarations never register.
#[test]
fn styles_v4_declaration_order() {
    let units: Vec<Vec<(String, bool)>> = RAW_V4
        .iter()
        .map(|u| u.iter().map(|(n, i)| (n.to_string(), *i)).collect())
        .collect();
    let expected: Vec<String> = EXPECTED_V4.iter().map(ToString::to_string).collect();
    assert_eq!(inheriting_style_order(&units), expected);
}

/// Accessibility impls keep first-insertion (unit) order
/// (`PreLink.java:1018-1028,1629-1645`): feeding sorted-def order
/// (`p0.Acc0` first) must not win over unit order, and reversing
/// unit order reverses the output (order follows the input, not
/// the names).
#[test]
fn accessibility_order_is_unit_insertion_order() {
    let units: Vec<Vec<String>> = vec![
        vec!["pkg46.Impl46".to_string()],
        vec!["p0.Acc0".to_string()],
    ];
    assert_eq!(
        accessibility_order(&units),
        vec!["pkg46.Impl46".to_string(), "p0.Acc0".to_string()]
    );
    // Reversed unit order reverses the output correspondingly.
    let units: Vec<Vec<String>> = vec![
        vec!["p0.Acc0".to_string()],
        vec!["pkg46.Impl46".to_string()],
    ];
    assert_eq!(
        accessibility_order(&units),
        vec!["p0.Acc0".to_string(), "pkg46.Impl46".to_string()]
    );
}

/// Negative controls for declaration order: permuting the input
/// permutes the output with membership preserved (same sorted
/// set), determinism holds (repeat calls agree), and dropping a
/// declaration drops exactly that style.
#[test]
fn inheriting_style_order_permutation_preserves_membership() {
    let forward: Vec<Vec<(String, bool)>> = vec![vec![
        ("color".to_string(), true),
        ("fontSize".to_string(), true),
        ("kerning".to_string(), true),
    ]];
    let mut reversed = forward.clone();
    reversed[0].reverse();
    let forward_out = inheriting_style_order(&forward);
    let reversed_out = inheriting_style_order(&reversed);
    assert_eq!(forward_out, vec!["color", "fontSize", "kerning"]);
    assert_eq!(reversed_out, vec!["kerning", "fontSize", "color"]);
    let mut a = forward_out.clone();
    let mut b = reversed_out.clone();
    a.sort();
    b.sort();
    assert_eq!(a, b);
    assert_eq!(inheriting_style_order(&forward), forward_out);
    let dropped: Vec<Vec<(String, bool)>> = vec![vec![
        ("color".to_string(), true),
        ("kerning".to_string(), true),
    ]];
    assert_eq!(
        inheriting_style_order(&dropped),
        vec!["color".to_string(), "kerning".to_string()]
    );
}
