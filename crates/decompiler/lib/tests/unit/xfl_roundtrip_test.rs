// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sample-SWF XFL round-trip:
//! SWF -> XFL package on disk -> repo compiler XFL entry
//! (`open_package` + `lower_document`) -> assembled SWF
//! -> ffdec parse + ABC decode + inventory equivalence.
//! Byte identity is not required (parity scope).
//!
//! Boundary surfaces that cannot round-trip yet are
//! stripped test-locally and *counted from the model*
//! (never silently; see `xfl_roundtrip_support_test`):
//! library-face static text (faces are the document
//! library fonts — sample: Raleway Thin, Myriad Pro Bold,
//! 冬青黑体简体中文 W3; 296 elements across 25 symbols) is
//! stripped here so the census stays comparable; project
//! font carriage itself is proven synthetically by
//! `xfl_font_roundtrip_test` (exported TTF + `fontFile`
//! resolution). AS3 whole-SWF
//! packs (incl. sound embed/linkage classes) are now
//! emitted into `scripts/` by the converter; the
//! recompiled sound chars are the distinct placement
//! sounds plus exported linkage sound media (the
//! sample has no timeline placements; placement
//! carriage itself is proven synthetically by
//! `xfl_sound_placement_test`).

use crate::xfl_roundtrip_graphics_test::main_total_frames;
use crate::xfl_roundtrip_support_test::{
    Reach, count_hinted_frames, kind_counts, main_scripted, reachable, scripted_remaining,
    strip_library_static,
};
use ash_driver::adapters::xfl::lower_document;
use ash_driver::adapters::xfl::open_package;
use ffdec_swf::swf::Swf;
use ffdec_swf::tags::resolved_tag::ResolvedTag;
use ffdec_xfl::xfl::FlaVersion;
use ffdec_xfl::xfl::XflExportSettings;
use ffdec_xfl::xfl::export::export_package_with;

fn sample_path() -> String {
    std::env::var("FFDEC_SDT_SWF").unwrap_or_else(|_| {
        format!(
            "{}/tmp/sdtl2_revival_source/sby_loader_pack_17_545d/Loader5.45/SDT.swf",
            std::env::var("HOME").unwrap_or_default()
        )
    })
}

/// Assemble (scaffolding around `lower_document` output:
/// header from the original + timeline-class ABC tags
/// and SymbolClass links + lowered document tags).
fn assemble_swf(
    orig: &Swf,
    tags: Vec<swf::Tag<'_>>,
    classes: &[(String, u16, Vec<u8>)],
) -> Result<Vec<u8>, swf::error::Error> {
    let header = swf::Header {
        compression: swf::Compression::None,
        version: u8::try_from(orig.version).unwrap_or(10),
        stage_size: swf::Rectangle {
            x_min: swf::Twips::new(orig.display_rect.x_min),
            x_max: swf::Twips::new(orig.display_rect.x_max),
            y_min: swf::Twips::new(orig.display_rect.y_min),
            y_max: swf::Twips::new(orig.display_rect.y_max),
        },
        frame_rate: swf::Fixed8::from_f32(orig.frame_rate),
        num_frames: u16::try_from(orig.frame_count).unwrap_or(1),
    };
    let mut all_tags: Vec<swf::Tag<'_>> = Vec::new();
    let mut links = Vec::new();
    for (name, id, abc) in classes {
        all_tags.push(swf::Tag::DoAbc2(swf::DoAbc2 {
            flags: swf::DoAbc2Flag::empty(),
            name: swf::SwfStr::from_utf8_str(name),
            data: abc,
        }));
        links.push(swf::SymbolClassLink {
            id: *id,
            class_name: swf::SwfStr::from_utf8_str(name),
        });
    }
    if !links.is_empty() {
        all_tags.push(swf::Tag::SymbolClass(links));
    }
    all_tags.extend(tags);
    let mut out = Vec::new();
    swf::write_swf(&header, &all_tags, &mut out)?;
    Ok(out)
}

fn assert_header(orig: &Swf, re: &Swf, document: &ash_xfl::DomDocument, gridded: usize) {
    assert_eq!(re.version, orig.version);
    assert_eq!(re.frame_rate, orig.frame_rate);
    assert_eq!(re.display_rect.x_min, orig.display_rect.x_min);
    assert_eq!(re.display_rect.x_max, orig.display_rect.x_max);
    assert_eq!(re.display_rect.y_min, orig.display_rect.y_min);
    assert_eq!(re.display_rect.y_max, orig.display_rect.y_max);
    assert_eq!(re.frame_count, orig.frame_count);
    let show_frames = re
        .tags
        .iter()
        .filter(|t| matches!(t, ResolvedTag::ShowFrame(_)))
        .count();
    assert_eq!(
        show_frames,
        main_total_frames(document),
        "main timeline frames"
    );
    let grid_tags = re
        .tags
        .iter()
        .filter(|t| matches!(t, ResolvedTag::DefineScalingGrid(_)))
        .count();
    assert_eq!(grid_tags, gridded, "scaling-grid tags");
}

fn assert_kinds(orig: &Swf, re: &Swf, reach: &Reach) {
    let kinds = kind_counts(re);
    let get = |k: &str| kinds.get(k).copied().unwrap_or(0);
    assert_eq!(
        get("sprite") + get("button") + reach.shape_graphics,
        reach.syms.len(),
        "reachable timeline symbols (single-shape graphics place shapes directly)"
    );
    assert_eq!(get("edittext"), reach.dyn_text, "dynamic text chars");
    assert_eq!(
        get("text"),
        reach.static_kept,
        "non-library static text chars"
    );
    assert_eq!(get("image"), reach.bitmaps.len(), "reachable bitmap chars");
    assert_eq!(
        get("sound"),
        reach.sound_names.len(),
        "sound chars (placements + linkage media)"
    );
    assert_eq!(get("font"), reach.dyn_faces.len(), "dynamic device fonts");
    // Shape tweens (hinted and raw fallback) emit DefineMorphShape:
    // the recompiled SWF keeps the original morph character count.
    assert_eq!(
        get("morph"),
        kind_counts(orig).get("morph").copied().unwrap_or(0),
        "recompiled morph chars"
    );
    assert!(kind_counts(orig).get("morph").copied().unwrap_or(0) > 0);
}

/// Bitmap-fill mode census of the recompiled SWF: every
/// original bitmap fill is clipped (0x41 smoothed /
/// 0x43 non-smoothed, FFDec `swf2xml` census), and the
/// library `allowSmoothing` must keep both modes alive
/// through XFL (the non-smoothed count was zero while
/// the compiler hard-coded smoothed fills).
fn assert_bitmap_fill_modes(re: &Swf) {
    use ffdec_swf::types::fill_style::FillStyle;
    use ffdec_swf::types::line_style_array::LineStyleArray;
    use ffdec_swf::types::shape_with_style::ShapeWithStyle;
    use ffdec_swf::types::shaperecords::shape_record::ShapeRecord;
    fn count_shape(shapes: &ShapeWithStyle, counts: &mut std::collections::BTreeMap<i32, usize>) {
        let mut bump = |fill_type: i32| *counts.entry(fill_type).or_insert(0) += 1;
        for fill in &shapes.fill_styles.fill_styles {
            bump(fill.fill_style_type);
        }
        for record in &shapes.shape_records {
            if let ShapeRecord::StyleChange(scr) = record
                && scr.state_new_styles
                && let Some(new_fills) = &scr.fill_styles
            {
                for fill in &new_fills.fill_styles {
                    bump(fill.fill_style_type);
                }
            }
        }
        if let LineStyleArray::V2(lines) = &shapes.line_styles {
            for line in lines {
                if line.has_fill_flag
                    && let Some(fill) = &line.fill_type
                {
                    bump(fill.fill_style_type);
                }
            }
        }
    }
    fn count_tags(tags: &[ResolvedTag], counts: &mut std::collections::BTreeMap<i32, usize>) {
        for tag in tags {
            match tag {
                ResolvedTag::DefineShape(t) => count_shape(&t.shapes, counts),
                ResolvedTag::DefineShape2(t) => count_shape(&t.shapes, counts),
                ResolvedTag::DefineShape3(t) => count_shape(&t.shapes, counts),
                ResolvedTag::DefineShape4(t) => count_shape(&t.shapes, counts),
                ResolvedTag::DefineMorphShape(t) => {
                    for fill in &t.morph_fill_styles.fill_styles {
                        *counts.entry(fill.fill_style_type).or_insert(0) += 1;
                    }
                }
                ResolvedTag::DefineMorphShape2(t) => {
                    for fill in &t.morph_fill_styles.fill_styles {
                        *counts.entry(fill.fill_style_type).or_insert(0) += 1;
                    }
                }
                ResolvedTag::DefineSprite(t) => count_tags(&t.sub_tags, counts),
                _ => {}
            }
        }
    }
    let mut counts = std::collections::BTreeMap::new();
    count_tags(&re.tags, &mut counts);
    let get = |fill_type: i32| counts.get(&fill_type).copied().unwrap_or(0);
    eprintln!("recompiled bitmap-fill census: {counts:?}");
    assert!(get(FillStyle::CLIPPED_BITMAP) > 0, "smoothed clipped fills");
    assert!(
        get(FillStyle::NON_SMOOTHED_CLIPPED_BITMAP) > 0,
        "non-smoothed clipped fills"
    );
    assert_eq!(
        get(FillStyle::REPEATING_BITMAP) + get(FillStyle::NON_SMOOTHED_REPEATING_BITMAP),
        0,
        "repeating fills (original has none)"
    );
}

fn assert_abc(re: &Swf, scripted_left: usize, classes_len: usize) {
    assert_eq!(classes_len, scripted_left, "scripted symbols lowered");
    let mut abc_tags = 0usize;
    for tag in &re.tags {
        if let ResolvedTag::DoAbc2(t) = tag {
            abc_tags += 1;
            let Ok(abc) = ash_abc_core::structured::decode_abc(&t.abc_data.get_range_data()) else {
                panic!("recompiled ABC decodes");
            };
            assert!(!abc.bodies.is_empty(), "recompiled ABC has bodies");
        }
    }
    assert!(abc_tags >= classes_len, "ABC tags present");
}

fn assert_equivalence(
    orig: &Swf,
    re: &Swf,
    document: &ash_xfl::DomDocument,
    reach: &Reach,
    scripted_left: usize,
    classes_len: usize,
    gridded: usize,
) {
    assert_header(orig, re, document, gridded);
    assert_kinds(orig, re, reach);
    assert_bitmap_fill_modes(re);
    assert_abc(re, scripted_left, classes_len);
}

/// Whether the authored publish settings name a
/// `DocumentClass` other than the derived
/// `<pkg>.MainTimeline` (then the main timeline is
/// owned from `scripts/*.as` and generates no class).
fn authored_main_class(package: &ash_xfl::XflPackage) -> bool {
    package
        .parse_publish_settings()
        .ok()
        .flatten()
        .and_then(|s| {
            s.active()
                .and_then(|p| p.flash.as_ref().and_then(|f| f.document_class.clone()))
        })
        .is_some_and(|dc| dc != format!("{}.MainTimeline", package.document_package_name()))
}

#[test]
fn sample_xfl_round_trip() {
    let path = sample_path();
    let Ok(bytes) = std::fs::read(&path) else {
        eprintln!("round-trip skipped: {path} not readable");
        return;
    };
    let orig = Swf::from_bytes(&bytes).expect("sample parses");
    // Phase timings (profiling), visible with
    // `--nocapture`: export / open+support / lower / assemble.
    let t_total = std::time::Instant::now();
    let mut t_phase = std::time::Instant::now();

    let dir = std::env::temp_dir().join(format!("ffdec-xfl-roundtrip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let export = export_package_with(
        &orig,
        &dir,
        XflExportSettings::default(),
        FlaVersion::Cs6,
        "Sample",
    )
    .expect("XFL export succeeds");
    let d_export = t_phase.elapsed();
    t_phase = std::time::Instant::now();
    let (package, document, symbols) = open_package(&dir).expect("package opens");
    assert_eq!(
        symbols.len(),
        export.symbols.len(),
        "disk package resolves every exported symbol"
    );

    // Whole-SWF AS3 packs emitted into scripts/ (converter
    // wiring, Java XFLConverter.java:6823), including the
    // sound-linkage classes as plain Sound subclasses
    // (FLA-mode linkage; no [Embed] under Java XFL
    // settings). Compiler consumption of scripts/ packs
    // (linker staging) is not yet wired, so recompiled
    // sound chars remain timeline-placement sounds only.
    let script_paths: std::collections::HashSet<&str> = export
        .extra_files
        .iter()
        .map(|(p, _)| p.as_str())
        .filter(|p| p.starts_with("scripts/"))
        .collect();
    assert!(!script_paths.is_empty(), "AS3 packs emitted into scripts/");
    let linkage_sounds: Vec<String> = export
        .document
        .media
        .iter()
        .filter(|m| m.kind == ash_xfl::MediaKind::Sound)
        .filter_map(|m| m.raw_attrs.get("linkageClassName").cloned())
        .collect();
    assert!(!linkage_sounds.is_empty(), "sound linkage classes present");
    for class in &linkage_sounds {
        let expect = format!("scripts/{}.as", class.replace('.', "/"));
        assert!(
            script_paths.contains(expect.as_str()),
            "sound embed class {class} emitted as {expect}"
        );
    }

    // Boundary strips (counted in support, applied to clones).
    // Scripted+tweened timelines lower through the generator
    // seam (flex-media Tweened wall removed): no strip here.
    let (mut doc, mut syms) = (document.clone(), symbols.clone());
    // Authored morph hints survive: flex-media snaps hints
    // vertex-first, so hinted spans lower as authored.
    let hinted_frames = count_hinted_frames(&document, &symbols);
    let stripped_static = strip_library_static(&mut doc, &mut syms, &document);
    assert!(hinted_frames > 0, "hinted-span coverage present");
    assert!(stripped_static > 0, "library static-text boundary present");

    let reach = reachable(&document, &symbols);
    // Reachable symbols carrying an authored scale grid
    // (negative corners included) each emit DefineScalingGrid.
    let gridded = symbols
        .iter()
        .filter(|s| {
            s.scale_grid_corners.is_some() && reach.syms.contains(s.name.as_deref().unwrap_or(""))
        })
        .count();
    assert!(gridded > 0, "scale-grid coverage present");
    // Expected classes: reachable scripted symbols + the
    // document class when scripted and not authored-owned.
    let scripted_left = scripted_remaining(&symbols, &reach)
        + usize::from(main_scripted(&document) && !authored_main_class(&package));

    let d_open = t_phase.elapsed();
    t_phase = std::time::Instant::now();
    let (tags, classes) = lower_document(
        &doc,
        &syms,
        &package,
        &ash_resolve::abc_emit::EmitOptions::default(),
        None,
    )
    .expect("boundary-stripped package lowers");
    let d_lower = t_phase.elapsed();
    t_phase = std::time::Instant::now();

    let out = assemble_swf(&orig, tags, &classes).expect("assemble swf");
    let re = Swf::from_bytes(&out).expect("recompiled parses");
    assert_equivalence(
        &orig,
        &re,
        &document,
        &reach,
        scripted_left,
        classes.len(),
        gridded,
    );

    eprintln!(
        "sdt xfl round-trip phases: export={d_export:?} open+support={d_open:?} lower={d_lower:?} assemble+parse={:?} total={:?}",
        t_phase.elapsed(),
        t_total.elapsed()
    );
    let _ = std::fs::remove_dir_all(&dir);
}
