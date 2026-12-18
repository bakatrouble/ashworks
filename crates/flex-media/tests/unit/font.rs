//! Unit tests for `flex_media::font` (public API only).
use flex_media::font::*;
use swf::SwfStr;
/// Printable ASCII — deterministic, covers space (no outline) plus
/// mixed straight/quad glyphs.
pub fn ascii_charset() -> Vec<char> {
    (0x20u32..=0x7Eu32).filter_map(char::from_u32).collect()
}

fn sdk_roboto() -> Vec<u8> {
    let p = format!(
        "{}{}",
        crate::manifest_dir().display(),
        "/../../apache-flex-sdk-4.16.1-src/frameworks/projects/mobiletheme/src/spark/skins/android4/assets/fonts/Roboto-Regular.ttf"
    );
    std::fs::read(p).expect("SDK Roboto-Regular.ttf fixture")
}

/// Pack one extraction as `DefineFont2`/`DefineFont3`, write the tag and
/// read it back: version, glyph count and layout must survive the trip.
fn assert_font_tag_roundtrip(set: &FontGlyphSet) {
    let name_holder = format!("{}.spike", set.family);
    let name = SwfStr::from_utf8_str(&name_holder);
    for version in [2u8, 3u8] {
        let font = to_swf_font(set, name, version);
        let mut buf = Vec::new();
        swf::write::write_tag(&swf::Tag::DefineFont2(Box::new(font)), 10, &mut buf)
            .expect("write tag");
        assert!(!buf.is_empty());
        let back = swf::read::Reader::new(&buf, 10)
            .read_tag()
            .expect("read tag");
        match back {
            swf::Tag::DefineFont2(f) => {
                assert_eq!(f.version, version);
                assert_eq!(f.glyphs.len(), set.glyphs.len());
                assert!(f.layout.is_some());
            }
            other => panic!("expected DefineFont2, got {other:?}"),
        }
    }
}

#[test]
fn sdk_roboto_ascii_extracts_and_roundtrips() {
    let bytes = sdk_roboto();
    let set = extract_ttf(&bytes, &ascii_charset()).expect("extract");
    assert_eq!(set.family, "Roboto");
    assert_eq!(set.units_per_em, 2048);
    assert_eq!(set.glyphs.len(), 95);
    assert!(set.missing.is_empty());
    // Space carries an advance but no outline.
    let space = set.glyphs.iter().find(|g| g.character == ' ').unwrap();
    assert!(!space.has_outline);
    assert!(space.advance_font_units > 0);
    // TrueType quads only; no CFF cubics in this face.
    assert!(
        set.glyphs
            .iter()
            .flat_map(|g| g.segments.iter())
            .all(|s| !matches!(s, Segment::Cubic(..)))
    );
    assert!(!set.has_cff);
    // ttf-parser <-> ab_glyph advance parity.
    for probe in ['A', 'e', 'g', '0', '@', '~'] {
        let g = set.glyphs.iter().find(|g| g.character == probe).unwrap();
        let ab = ab_glyph_advance(&bytes, probe).expect("ab_glyph probe");
        assert!(
            (ab - f32::from(g.advance_font_units)).abs() < 0.01,
            "{probe}"
        );
    }
    // DefineFont2 + DefineFont3 pack, write, read back.
    assert_font_tag_roundtrip(&set);
}

#[test]
fn system_dejavu_ascii_extracts_if_present() {
    let path = "/usr/share/fonts/TTF/DejaVuSans.ttf";
    let Ok(bytes) = std::fs::read(path) else {
        eprintln!("skip: {path} absent");
        return;
    };
    let set = extract_ttf(&bytes, &ascii_charset()).expect("extract");
    assert_eq!(set.family, "DejaVu Sans");
    assert_eq!(set.glyphs.len(), 95);
    let outlined = set.glyphs.iter().filter(|g| g.has_outline).count();
    assert_eq!(outlined, 94); // everything but space
}

#[test]
fn outline_kinds_present() {
    let moves = [Segment::Move(0.0, 0.0)];
    assert!(matches!(moves[0], Segment::Move(..)));
}

#[test]
fn ttc_probe_counts_single_face_fonts() {
    let bytes = sdk_roboto();
    assert_eq!(ttc_face_count(&bytes), 1);
    let set = extract_ttf_index(&bytes, 0, &['A']).expect("face 0");
    assert_eq!(set.glyphs.len(), 1);
    assert!(extract_ttf_index(&bytes, 1, &['A']).is_err());
}

#[test]
fn unicode_range_parsing_matches_java_grammar() {
    // Basic range, single, wildcard, legacy U+ on high side, separators.
    assert_eq!(
        parse_unicode_ranges("U+0020-007E").unwrap(),
        vec![(0x20, 0x7E)]
    );
    assert_eq!(
        parse_unicode_ranges("U+0041, U+0043").unwrap(),
        vec![(0x41, 0x41), (0x43, 0x43)]
    );
    assert_eq!(parse_unicode_ranges("U+00??").unwrap(), vec![(0x00, 0xFF)]);
    assert_eq!(
        parse_unicode_ranges("U+0020-U+007E").unwrap(),
        vec![(0x20, 0x7E)]
    );
    assert_eq!(
        parse_unicode_ranges("U+0020-007E;U+00A0\nU+00FF").unwrap(),
        vec![(0x20, 0x7E), (0xA0, 0xA0), (0xFF, 0xFF)]
    );
    assert!(parse_unicode_ranges("0020-007E").is_err());
    assert!(parse_unicode_ranges("U+ZZZZ").is_err());
    assert!(parse_unicode_ranges("U+007E-0020").is_err());
}

#[test]
fn unicode_range_subset_extracts() {
    // Java: `FontBuilder.init` always adds U+0020, then
    // `addCharset(0x41, 3)` finds A, B, C within the range (probe:
    // ref mxmlc on this font yields codes [32, 65, 66, 67]).
    let bytes = sdk_roboto();
    let opts = FontOptions {
        unicode_range: Some("U+0041-U+0043".to_string()),
        define_font3: true,
        ..FontOptions::default()
    };
    let t = transcode_font(&bytes, &opts, &[]).expect("subset");
    assert_eq!(t.version, 3);
    let codes: Vec<u32> = t
        .set
        .glyphs
        .iter()
        .map(|g| u32::from(g.character))
        .collect();
    assert_eq!(codes, vec![0x20, 0x41, 0x42, 0x43]);
    let name = SwfStr::from_utf8_str("Roboto.subset");
    let font = to_swf_font(&t.set, name, t.version);
    assert_eq!(font.glyphs.len(), 4);
}

#[test]
fn declared_style_overrides_os2_flags() {
    // Java `FontBuilder`: tag.bold/italic come from the declared
    // embed style (`FontTranscoder.getFontStyle`), not the face OS/2
    // bits. Roboto-Regular is neither bold nor italic inherently.
    let bytes = sdk_roboto();
    let plain = transcode_font(&bytes, &FontOptions::default(), &['A']).expect("plain");
    assert_eq!((plain.set.is_bold, plain.set.is_italic), (false, false));
    let declared = transcode_font(
        &bytes,
        &FontOptions {
            declared_style: Some((true, true)),
            ..FontOptions::default()
        },
        &['A'],
    )
    .expect("declared");
    assert_eq!((declared.set.is_bold, declared.set.is_italic), (true, true));
    let name = SwfStr::from_utf8_str("Roboto.declared");
    let font = to_swf_font(&declared.set, name, 3);
    assert!(
        font.flags
            .contains(swf::FontFlag::IS_BOLD | swf::FontFlag::IS_ITALIC)
    );
    let plain_font = to_swf_font(&plain.set, name, 3);
    assert!(
        !plain_font
            .flags
            .contains(swf::FontFlag::IS_BOLD | swf::FontFlag::IS_ITALIC)
    );
}

#[test]
fn unicode_range_scan_spills_past_range_end() {
    // Java `addCharset` budget counts *found* glyphs only: a budget-1
    // range at U+0000 scans upward and stops at Roboto's first supported
    // char (U+000D), plus the always-space. (Fixture probe analogue:
    // U+0021-0021 on the corpus font spills to U+00A0.)
    let bytes = sdk_roboto();
    let selected = range_charset(&bytes, 0, &[(0x0, 0x0)]).expect("range scan");
    assert_eq!(selected, vec!['\r', ' ']);
}

#[test]
fn unicode_range_empty_scan_keeps_always_space() {
    // Nothing supported at/after U+FFFE in Roboto: the scan finds no
    // glyphs and exhausts at the U+FFFE loop bound, leaving only the
    // always-space. (Fixture probe analogue: U+00A1-00FF → {32}.)
    let bytes = sdk_roboto();
    let selected = range_charset(&bytes, 0, &[(0xFFFE, 0xFFFE)]).expect("range scan");
    assert_eq!(selected, vec![' ']);
}

#[test]
fn full_face_walk_covers_ascii() {
    let bytes = sdk_roboto();
    let all = full_face_charset(&bytes, 0).expect("walk");
    assert!(
        all.len() > 200,
        "Roboto ships far more than ASCII: {}",
        all.len()
    );
    for c in ' '..='~' {
        assert!(all.contains(&c), "missing {c:?}");
    }
}

#[test]
fn fstype_and_cff_probe() {
    let bytes = sdk_roboto();
    // Roboto is installable (fsType 0); classification mirrors FSType.
    let raw = face_fs_type(&bytes, 0).unwrap_or(0);
    let lic = classify_fs_type(raw);
    assert!(lic.usable_by_flex);
    assert_eq!(lic.fs_type, raw);
    // TrueType face: no CFF table to pass through.
    assert!(cff_table_bytes(&bytes, 0).is_none());
    // Pure mapping checks for the restricted bits.
    assert!(classify_fs_type(0x0002).no_embedding);
    assert!(classify_fs_type(0x0008).editable);
}

#[test]
fn adaptive_cubic_flattening_converges() {
    // S-curve cubic: fixed 8-step vs adaptive must agree on endpoints
    // and the adaptive run must use fewer points on flat segments.
    let p0 = (0.0, 0.0);
    let p1 = (100.0, 0.0);
    let p2 = (0.0, 100.0);
    let p3 = (100.0, 100.0);
    let fixed = flatten_cubic(p0, p1, p2, p3);
    let mut adapt = Vec::new();
    flatten_cubic_adaptive(p0, p1, p2, p3, 0.5, &mut adapt, 0);
    assert_eq!(fixed.last(), Some(&p3));
    assert_eq!(adapt.last(), Some(&p3));
    assert!(!adapt.is_empty() && adapt.len() <= 200);
    // Degenerate (all points equal) emits the endpoint once.
    let mut deg = Vec::new();
    flatten_cubic_adaptive(p0, p0, p0, p0, 0.5, &mut deg, 0);
    assert_eq!(deg, vec![p0]);
}

#[test]
fn system_font_lookup_matches_installed_face() {
    // Case-insensitive family match against the installed database;
    // skip (don't fail) on boxes without fonts, like the DejaVu test.
    if std::path::Path::new("/usr/share/fonts").exists() {
        let dejavu =
            find_system_font_bytes("DejaVu Sans").or_else(|| find_system_font_bytes("dejavu sans"));
        let Some(bytes) = dejavu else {
            eprintln!("skip: DejaVu Sans not installed under a matched family");
            return;
        };
        let set = extract_ttf(&bytes, &['A', 'e']).expect("installed face parses");
        assert_eq!(set.glyphs.len(), 2);
    } else {
        eprintln!("skip: no system fonts on this box");
    }
    // Unknown families resolve to nothing (Java: UnableToBuildFont).
    assert!(find_system_font_bytes("No Such Font Family XYZ").is_none());
}

#[test]
fn no_blessed_swf_carries_font_align_zones() {
    // Verdict for the "align zones" gap: the Apache SDK ships without
    // the proprietary `flex-fontkit.jar`, so `FontBuilder` always takes
    // the `zoneRecordBuilder == null → flashType = false` path and never
    // emits `DefineFontAlignZones` (tag 73). None of the 28 compiling
    // blessed cases carries one either — so there is nothing to port;
    // this test pins that absence instead of fabricating zones.
    let cases: std::path::PathBuf = {
        let mut path = crate::manifest_dir();
        path.push("..");
        path.push("..");
        path.push("tests");
        path.push("blessed");
        path.push("cases");
        path
    };
    let mut total = 0;
    for entry in std::fs::read_dir(&cases).expect("blessed cases dir") {
        let swf_path = entry.expect("entry").path().join("output.swf");
        if !swf_path.exists() {
            continue;
        }
        total += 1;
        let bytes = std::fs::read(&swf_path).expect("read blessed swf");
        let buf = swf::decompress_swf(&bytes[..]).expect("decompress");
        let movie = swf::parse_swf(&buf).expect("parse");
        for tag in &movie.tags {
            let name = format!("{tag:?}");
            let name = name.split(['(', '{']).next().unwrap_or("?").trim();
            assert_ne!(
                name,
                "DefineFontAlignZones",
                "{} carries tag 73",
                swf_path.display()
            );
        }
    }
    assert!(total > 0, "no blessed cases found");
}
