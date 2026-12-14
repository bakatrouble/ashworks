//! Synthetic `Styles.getInheritingStyles` + `PreLink` union order
//! (`flex2/compiler/css/Styles.java:56-141`,
//! `flex2/tools/PreLink.java:983-1016,1762-1788`) and batch2 wave
//! append order (`flex2/compiler/CompilerAPI.java:413-425,446-588`).
//!
//! Style vectors were produced by the reference JDK's own
//! `java.util.HashMap(16)` / `HashSet` staging (declMap put order
//! with inherit-conflict rejection, keySet walk into a temp set,
//! `addAll` into the outer set) — Java 8 and Java 21 agree byte for
//! byte on these inputs; the Rust simulation must reproduce them
//! exactly, including the >12-entry resize cases.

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
const EXPECTED_V1: &[&str] = &[
    "kerning",
    "breakOpportunity",
    "textDecoration",
    "fontSize",
    "contentBackgroundColor",
    "textRollOverColor",
];

/// Same-bin collisions at the final capacity across two units:
/// kerning/breakOpportunity (bin 2), textDecoration/
/// contentBackgroundColor (bin 42), fontSize/textRollOverColor
/// (bin 58 at capacity 128; smaller here) — first-insertion order
/// within each bin follows unit order.
#[test]
fn styles_v1_matches_jdk() {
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
    "textDecoration",
    "contentBackgroundColor",
    "fontLookup",
    "s11",
    "s00",
    "s10",
    "s13",
    "s02",
    "s12",
    "s01",
    "s15",
    "s04",
    "s14",
    "s03",
    "s17",
    "s06",
    "s16",
    "s05",
    "s19",
    "s08",
    "s18",
    "s07",
    "s09",
];

/// Resize case: 23 inheriting + interleaved non-inheriting
/// declarations drive declMap past two thresholds (16 -> 32 -> 64)
/// and the outer set past one (16 -> 32); the bin-42 trio leads
/// the outer walk.
#[test]
fn styles_v2_matches_jdk() {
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
const EXPECTED_V3: &[&str] = &["clearFloats", "textDecoration"];

/// declMap capacity (128, from 60 filler declarations) exceeds
/// the outer capacity (16): textDecoration and clearFloats share
/// bin 10 at capacity 16 but split at 128 (42 vs 26), so the
/// declMap walk feeds clearFloats first despite ABC order.
#[test]
fn styles_v3_matches_jdk() {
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
fn styles_v4_matches_jdk() {
    let units: Vec<Vec<(String, bool)>> = RAW_V4
        .iter()
        .map(|u| u.iter().map(|(n, i)| (n.to_string(), *i)).collect())
        .collect();
    let expected: Vec<String> = EXPECTED_V4.iter().map(ToString::to_string).collect();
    assert_eq!(inheriting_style_order(&units), expected);
}

/// Accessibility impls: `pkg46.Impl46` and `p0.Acc0` share bucket 4
/// at the default capacity (16), so the outer `HashSet` walk keeps
/// first-insertion (unit) order within the bucket
/// (`PreLink.java:1018-1028,1629-1645`). Feeding sorted-def order
/// (`p0.Acc0` first) would flip the pair; unit order must win.
#[test]
fn accessibility_order_keeps_unit_insertion_within_bucket() {
    let units: Vec<Vec<String>> = vec![
        vec!["pkg46.Impl46".to_string()],
        vec!["p0.Acc0".to_string()],
    ];
    assert_eq!(
        accessibility_order(&units),
        vec!["pkg46.Impl46".to_string(), "p0.Acc0".to_string()]
    );
    // Reversed unit order reverses the bucket walk correspondingly.
    let units: Vec<Vec<String>> = vec![
        vec!["p0.Acc0".to_string()],
        vec!["pkg46.Impl46".to_string()],
    ];
    assert_eq!(
        accessibility_order(&units),
        vec!["p0.Acc0".to_string(), "pkg46.Impl46".to_string()]
    );
}
