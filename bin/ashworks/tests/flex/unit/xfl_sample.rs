//! Sample XFL CLI round-trip equivalence (sample-gated): the
//! same inventory checks as
//! `crates/ffdec-lib/tests/unit/xfl_roundtrip_test.rs`, over
//! the sample decompile at `$HOME/tmp/sdt-roundtrip`;
//! skipped when the sample is absent.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use super::xfl_project::parse_swf;
use super::{exit_n, flex_base, run_flex, scratch};

fn sample_dir() -> Option<PathBuf> {
    let path = std::env::var_os("FLEX_SDT_XFL").map_or_else(
        || {
            PathBuf::from(format!(
                "{}/tmp/sdt-roundtrip/SDT.xfl",
                std::env::var("HOME").unwrap_or_default()
            ))
        },
        PathBuf::from,
    );
    path.join("DOMDocument.xml").is_file().then_some(path)
}

#[derive(Default)]
struct Reach {
    syms: HashSet<String>,
    dyn_text: usize,
    static_kept: usize,
    bitmaps: HashSet<String>,
    dyn_faces: HashSet<String>,
    sound_frames: usize,
}

fn library_faces(doc: &flex_xfl::DomDocument) -> HashSet<String> {
    doc.fonts
        .iter()
        .filter_map(|f| f.raw_attrs.get("font").cloned())
        .collect()
}

fn is_library(run_face: Option<&str>, faces: &HashSet<String>) -> bool {
    run_face.is_some_and(|f| faces.contains(f.strip_suffix('*').unwrap_or(f)))
}

fn walk_element(
    el: &flex_xfl::TimelineElement,
    by_name: &HashMap<String, usize>,
    faces: &HashSet<String>,
    reach: &mut Reach,
    work: &mut Vec<usize>,
    seen: &mut HashSet<usize>,
) {
    use flex_xfl::ElementKind;
    if el.kind == ElementKind::SymbolInstance
        && let Some(r) = el.library_item_ref.as_deref()
        && let Some(&i) = by_name.get(r)
    {
        reach.syms.insert(r.to_string());
        if seen.insert(i) {
            work.push(i);
        }
    }
    if el.kind == ElementKind::BitmapInstance
        && let Some(r) = el.bitmap_item_ref.as_deref()
    {
        reach.bitmaps.insert(r.to_string());
    }
    if el.kind == ElementKind::Text
        && let Some(t) = &el.text
    {
        if t.dynamic || t.input {
            reach.dyn_text += 1;
            if let Some(f) = t.runs.first().and_then(|r| r.face.as_deref()) {
                reach
                    .dyn_faces
                    .insert(f.strip_suffix('*').unwrap_or(f).to_string());
            }
        } else if !t.runs.iter().any(|r| is_library(r.face.as_deref(), faces)) {
            reach.static_kept += 1;
        }
    }
    if let Some(shape) = &el.shape {
        for fill in shape
            .fills
            .iter()
            .map(|e| &e.fill)
            .chain(shape.strokes.iter().map(|e| &e.paint))
        {
            if let flex_xfl::FillKind::Bitmap {
                bitmap_path: Some(p),
                ..
            } = fill
            {
                reach.bitmaps.insert(p.clone());
            }
        }
    }
    for m in &el.members {
        walk_element(m, by_name, faces, reach, work, seen);
    }
}

fn walk_timeline(
    tl: &flex_xfl::Timeline,
    by_name: &HashMap<String, usize>,
    faces: &HashSet<String>,
    reach: &mut Reach,
    work: &mut Vec<usize>,
    seen: &mut HashSet<usize>,
) {
    fn layer(
        l: &flex_xfl::Layer,
        by_name: &HashMap<String, usize>,
        faces: &HashSet<String>,
        reach: &mut Reach,
        work: &mut Vec<usize>,
        seen: &mut HashSet<usize>,
    ) {
        for fr in &l.frames {
            if fr.raw_attrs.contains_key("soundName") {
                reach.sound_frames += 1;
            }
            for el in &fr.elements {
                walk_element(el, by_name, faces, reach, work, seen);
            }
        }
        for c in &l.children {
            layer(c, by_name, faces, reach, work, seen);
        }
    }
    for l in &tl.layers {
        layer(l, by_name, faces, reach, work, seen);
    }
}

fn reachable(document: &flex_xfl::DomDocument, symbols: &[flex_xfl::SymbolItem]) -> Reach {
    let by_name: HashMap<String, usize> = symbols
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.name.clone().map(|n| (n, i)))
        .collect();
    let faces = library_faces(document);
    let mut reach = Reach::default();
    let (mut work, mut seen) = (Vec::new(), HashSet::new());
    if let Some(main) = document.timelines.first() {
        walk_timeline(main, &by_name, &faces, &mut reach, &mut work, &mut seen);
    }
    while let Some(i) = work.pop() {
        if let Some(tl) = &symbols[i].timeline {
            walk_timeline(tl, &by_name, &faces, &mut reach, &mut work, &mut seen);
        }
    }
    reach
}

fn frame_scripted(frames: &flex_xfl::Timeline) -> bool {
    fn layer(l: &flex_xfl::Layer) -> bool {
        l.frames
            .iter()
            .any(|fr| fr.script.as_ref().is_some_and(|x| !x.is_empty()))
            || l.children.iter().any(layer)
    }
    frames.layers.iter().any(layer)
}

fn count_kinds(tags: &[swf::Tag<'_>], kinds: &mut BTreeMap<&'static str, usize>, abc: &mut usize) {
    for tag in tags {
        let key = match tag {
            swf::Tag::DefineSprite(s) => {
                count_kinds(&s.tags, kinds, abc);
                Some("sprite")
            }
            swf::Tag::DefineButton(_) | swf::Tag::DefineButton2(_) => Some("button"),
            swf::Tag::DefineText(_) | swf::Tag::DefineText2(_) => Some("text"),
            swf::Tag::DefineEditText(_) => Some("edittext"),
            swf::Tag::DefineFont(_) | swf::Tag::DefineFont2(_) | swf::Tag::DefineFont4(_) => {
                Some("font")
            }
            swf::Tag::DefineBits { .. }
            | swf::Tag::DefineBitsJpeg2 { .. }
            | swf::Tag::DefineBitsJpeg3(_)
            | swf::Tag::DefineBitsLossless(_) => Some("image"),
            swf::Tag::DefineSound(_) => Some("sound"),
            swf::Tag::DefineMorphShape(_) => Some("morph"),
            swf::Tag::DoAbc2(d) => {
                *abc += 1;
                let decoded =
                    abc_core::structured::decode_abc(d.data).expect("recompiled ABC decodes");
                assert!(!decoded.bodies.is_empty(), "recompiled ABC has bodies");
                None
            }
            _ => None,
        };
        if let Some(k) = key {
            *kinds.entry(k).or_default() += 1;
        }
    }
}

fn total_model_frames(document: &flex_xfl::DomDocument) -> usize {
    fn layer(l: &flex_xfl::Layer, max: &mut usize) {
        for fr in &l.frames {
            *max = (*max).max(fr.index + fr.duration as usize);
        }
        for c in &l.children {
            layer(c, max);
        }
    }
    let mut max = 0usize;
    if let Some(tl) = document.timelines.first() {
        for l in &tl.layers {
            layer(l, &mut max);
        }
    }
    max
}

/// Original-SWF header equivalence when the source is at
/// hand (the ffdec round-trip test's header rows).
fn assert_orig_header(header: &swf::Header) {
    let orig_path = std::env::var_os("FFDEC_SDT_SWF").map_or_else(
        || {
            PathBuf::from(format!(
                "{}/tmp/sdtl2_revival_source/sby_loader_pack_17_545d/Loader5.45/SDT.swf",
                std::env::var("HOME").unwrap_or_default()
            ))
        },
        PathBuf::from,
    );
    let Ok(orig_bytes) = std::fs::read(&orig_path) else {
        return;
    };
    let Ok(buf) = swf::decompress_swf(&orig_bytes[..]) else {
        return;
    };
    let buf: &'static swf::SwfBuf = Box::leak(Box::new(buf));
    let Ok(orig) = swf::parse_swf(buf) else {
        return;
    };
    let orig_header = orig.header.swf_header();
    assert_eq!(header.version, orig_header.version, "version");
    assert_eq!(header.frame_rate, orig_header.frame_rate, "frame rate");
    assert_eq!(header.stage_size, orig_header.stage_size, "stage rect");
    assert_eq!(header.num_frames, orig_header.num_frames, "frame count");
}

fn assert_kind_counts(movie: &swf::Swf<'_>, reach: &Reach, scripted_left: usize) {
    let (mut kinds, mut abc) = (BTreeMap::new(), 0usize);
    count_kinds(&movie.tags, &mut kinds, &mut abc);
    let get = |k: &str| kinds.get(k).copied().unwrap_or(0);
    assert_eq!(
        get("sprite") + get("button"),
        reach.syms.len(),
        "reachable symbols"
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
        reach.sound_frames,
        "timeline sound placements"
    );
    assert_eq!(get("font"), reach.dyn_faces.len(), "dynamic device fonts");
    assert_eq!(get("morph"), 0, "recompiled morph chars");
    assert!(
        abc >= scripted_left,
        "ABC tags {abc} >= scripted classes {scripted_left}"
    );
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "stage width expectation rounds px before casting"
)]
fn sample_xfl_cli_build_equivalence() {
    let Some(sample) = sample_dir() else {
        eprintln!("Sample CLI equivalence skipped: sample not readable");
        return;
    };
    // Phase timings (profiling), visible with
    // `--nocapture`: build vs parse+assert.
    let t_start = std::time::Instant::now();
    let dir = scratch("xfl-sdt-cli");
    let output = dir.join("sdt-out.swf");
    let mut args = flex_base(&dir, "build");
    args.push("--no-project".to_string());
    args.push("--output".to_string());
    args.push(output.to_string_lossy().into_owned());
    args.push(sample.to_string_lossy().into_owned());
    let (code, _out, err) = run_flex(&args);
    let d_build = t_start.elapsed();
    let t_parse = std::time::Instant::now();
    assert_eq!(exit_n(code), 0, "Sample CLI build stderr: {err}");

    let package = flex_xfl::XflPackage::open(&sample).expect("sample opens");
    let document = package.parse_document().expect("sample document parses");
    let symbols = package
        .resolve_symbols(&document)
        .expect("sample symbols resolve");
    let reach = reachable(&document, &symbols);
    let total_frames = total_model_frames(&document);
    let scripted_left = symbols
        .iter()
        .filter(|s| {
            reach.syms.contains(s.name.as_deref().unwrap_or(""))
                && s.timeline.as_ref().is_some_and(frame_scripted)
        })
        .count()
        + usize::from(document.timelines.first().is_some_and(frame_scripted));
    let gridded = symbols
        .iter()
        .filter(|s| {
            s.scale_grid_corners.is_some() && reach.syms.contains(s.name.as_deref().unwrap_or(""))
        })
        .count();

    let movie = parse_swf(&output);
    let header = movie.header.swf_header();
    assert_eq!(header.stage_size.x_min.get(), 0, "stage x_min");
    assert_eq!(
        (header.stage_size.x_max.get() - header.stage_size.x_min.get()) / 20,
        i32::try_from(document.stage.width as i64).unwrap_or(0),
        "stage width px"
    );
    let show_frames = movie
        .tags
        .iter()
        .filter(|t| matches!(t, swf::Tag::ShowFrame))
        .count();
    assert_eq!(
        show_frames,
        usize::from(header.num_frames),
        "header frame count equals emitted frames (model spans {total_frames})"
    );
    assert_orig_header(header);
    let grids = movie
        .tags
        .iter()
        .filter(|t| matches!(t, swf::Tag::DefineScalingGrid { .. }))
        .count();
    assert_eq!(grids, gridded, "scaling-grid tags");
    assert_kind_counts(&movie, &reach, scripted_left);
    eprintln!(
        "sdt xfl cli phases: build={d_build:?} parse+assert={:?} total={:?}",
        t_parse.elapsed(),
        t_start.elapsed()
    );
}
