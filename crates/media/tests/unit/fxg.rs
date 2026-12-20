//! Unit tests for `flex_media::fxg` (public API only).
use flex_media::fxg::*;

fn asset_fxg(name: &str) -> Option<Vec<u8>> {
    let rel = format!("frameworks/projects/framework/assets/{name}");
    let mut candidates = Vec::new();
    if let Some(home) = golden_harness::reference_sdk::reference_sdk_home() {
        candidates.push(home.join(&rel));
    }
    candidates.push(golden_harness::corpus::sdk_src_dir().join(&rel));
    candidates.iter().find_map(|p| std::fs::read(p).ok())
}

fn all_asset_fxgs() -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut bases = Vec::new();
    if let Some(home) = golden_harness::reference_sdk::reference_sdk_home() {
        bases.push(home.join("frameworks/projects/framework/assets"));
    }
    bases.push(golden_harness::corpus::sdk_src_dir().join("frameworks/projects/framework/assets"));
    for base in &bases {
        let Ok(entries) = std::fs::read_dir(base) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("fxg") {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&path) {
                out.push((
                    path.file_name().unwrap().to_string_lossy().into_owned(),
                    bytes,
                ));
            }
        }
        if !out.is_empty() {
            break;
        }
    }
    out.sort();
    out
}

#[test]
fn busy_cursor_shape_census_matches_reference_art() {
    let Some(bytes) = asset_fxg("BusyCursor.fxg") else {
        eprintln!("skip: BusyCursor.fxg absent");
        return;
    };
    let sprite = transcode_fxg(&bytes).expect("parse");
    // 4 layer Paths (+ 0 definitions, no gates in this fixture).
    let shapes: Vec<_> = sprite
        .shapes
        .iter()
        .filter(|s| s.mapping == FxgMapping::Shape)
        .collect();
    assert_eq!(shapes.len(), 4, "shapes: {:?}", sprite.shapes);
    assert!(sprite.gates.is_empty(), "gates: {:?}", sprite.gates);
    let fills: Vec<_> = shapes.iter().filter_map(|s| s.fill.clone()).collect();
    assert!(fills.iter().any(|f| matches!(f, FxgFill::Radial { .. })));
    assert!(fills.iter().any(|f| matches!(f, FxgFill::Linear { .. })));
    assert_eq!(
        fills
            .iter()
            .filter(|f| matches!(f, FxgFill::Solid { .. }))
            .count(),
        2
    );
    // Emission: same 4-shape art the reference compiled into Assets.swf.
    let swf = fxg_to_swf(&bytes, 1).expect("emit");
    assert_eq!(swf.main.shapes.len(), 4);
    assert_eq!(swf.main.placements.len(), 4);
    assert!(swf.main.gates.is_empty());
    for shape in &swf.main.shapes {
        assert_eq!(shape.version, 4);
        assert!(!shape.shape.is_empty());
    }
}

#[test]
fn all_sdk_fxg_files_parse() {
    let files = all_asset_fxgs();
    if files.is_empty() {
        eprintln!("skip: no SDK fxg fixtures");
        return;
    }
    assert!(files.len() >= 30, "saw {} fxg files", files.len());
    let mut gated = 0;
    for (name, bytes) in &files {
        let sprite = transcode_fxg(bytes).unwrap_or_else(|e| panic!("parse {name}: {e}"));
        let shapes = sprite
            .shapes
            .iter()
            .filter(|s| s.mapping == FxgMapping::Shape)
            .count();
        // Some fixtures are legitimately art-free (CloseButtonDisabled
        // is an empty skin; BrokenImage carries only an external
        // BitmapImage, gated). The rest must lower at least one shape.
        if name != "BrokenImage.fxg" && name != "CloseButtonDisabled.fxg" {
            assert!(shapes > 0, "{name}: no shapes");
        }
        if !sprite.gates.is_empty() {
            gated += 1;
        }
        let swf = fxg_to_swf(bytes, 1).unwrap_or_else(|e| panic!("emit {name}: {e}"));
        // Every shape is placed exactly once: on the root stage or in a group.
        let placed = swf
            .main
            .placements
            .iter()
            .chain(
                swf.main
                    .groups
                    .iter()
                    .flat_map(|group| group.placements.iter()),
            )
            .filter(|place| matches!(place.target, flex_media::FxgTarget::Shape(_)))
            .count();
        assert_eq!(placed, swf.main.shapes.len(), "{name}");
    }
    // Only BrokenImage.fxg gates (external BitmapImage raster).
    assert!(gated <= 2, "gated files: {gated}");
}

#[test]
fn drag_move_definitions_lower_separately() {
    let Some(bytes) = asset_fxg("DragMove.fxg") else {
        eprintln!("skip: DragMove.fxg absent");
        return;
    };
    let sprite = transcode_fxg(&bytes).expect("parse");
    assert_eq!(
        sprite.definitions,
        vec!["Drag_Cursors_Elements_Cursor".to_string()]
    );
    let swf = fxg_to_swf(&bytes, 1).expect("emit");
    assert_eq!(swf.definitions.len(), 1);
    assert!(!swf.definitions[0].1.shapes.is_empty());
}

#[test]
fn broken_image_records_raster_gate() {
    let Some(bytes) = asset_fxg("BrokenImage.fxg") else {
        eprintln!("skip: BrokenImage.fxg absent");
        return;
    };
    let sprite = transcode_fxg(&bytes).expect("parse");
    assert!(sprite.gates.iter().any(|g| g.element == "BitmapImage"));
    assert!(
        sprite.shapes.iter().any(|s| s.mapping == FxgMapping::Gated),
        "shapes: {:?}",
        sprite.shapes
    );
}

#[test]
fn path_data_covers_svg_syntax() {
    // Same arc/quad/cubic/relative corpus as the old parser-level test,
    // driven through the public entry points: classification must see a
    // filled Shape, and emission must lower quads to SWF curved edges
    // (cubics/arcs flatten to straight runs — SWF has no cubic record).
    fn emit_records(data: &str) -> Vec<swf::ShapeRecord> {
        let doc = format!(
            "<Graphic><Path data=\"{data}\"><fill><SolidColor color=\"#FF0000\"/></fill></Path></Graphic>"
        );
        let sprite = transcode_fxg(doc.as_bytes()).expect("classify path");
        assert_eq!(sprite.shapes.len(), 1);
        assert_eq!(sprite.shapes[0].mapping, FxgMapping::Shape);
        assert!(matches!(sprite.shapes[0].fill, Some(FxgFill::Solid { .. })));
        let build = fxg_to_swf(doc.as_bytes(), 1).expect("emit path");
        assert_eq!(build.main.shapes.len(), 1);
        build.main.shapes[0].shape.clone()
    }
    // Arcs + smooth quads/cubics.
    let arc = emit_records("M10 10 A 5 5 0 0 1 20 20 T 30 30 S 40 40 50 50 Z");
    assert!(
        arc.iter()
            .any(|r| matches!(r, swf::ShapeRecord::CurvedEdge { .. })),
        "smooth quad T must lower to a curved edge: {arc:?}"
    );
    assert!(
        arc.iter()
            .any(|r| matches!(r, swf::ShapeRecord::StraightEdge { .. })),
        "arc/cubic runs flatten to straight edges: {arc:?}"
    );
    // Relative + implicit repeats lower to straight runs only.
    let rel = emit_records("m0 0l10 0h10v10z");
    assert!(!rel.is_empty());
    assert!(
        rel.iter().all(|r| matches!(
            r,
            swf::ShapeRecord::StraightEdge { .. } | swf::ShapeRecord::StyleChange(_)
        )),
        "relative line path: {rel:?}"
    );
    // Quad + cubic mix from a real fixture (BusyCursor outline): the quad
    // survives as a curved edge.
    let mixed = emit_records("M17 8Q17.001367 5.6310547 15.925 3.7C10 10 20 20 30 30");
    assert!(
        mixed
            .iter()
            .any(|r| matches!(r, swf::ShapeRecord::CurvedEdge { .. })),
        "quad must lower to a curved edge: {mixed:?}"
    );
}

#[test]
fn malformed_fxg_errors() {
    assert!(transcode_fxg(b"not xml at all").is_err());
    assert!(transcode_fxg(b"<foo/>").is_err());
    assert!(fxg_to_swf(b"<Graphic><Path/></Graphic>", 1).is_err());
}

#[test]
fn fxg_sprite_roundtrips_through_flex_swf() {
    let Some(bytes) = asset_fxg("BusyCursor.fxg") else {
        eprintln!("skip: BusyCursor.fxg absent");
        return;
    };
    let swf_build = fxg_to_swf(&bytes, 7).expect("emit");
    let mut inner: Vec<swf::Tag<'_>> = Vec::new();
    for shape in &swf_build.main.shapes {
        inner.push(swf::Tag::DefineShape(Box::new(shape.clone())));
    }
    for place in &swf_build.main.placements {
        inner.push(swf::Tag::PlaceObject(Box::new(swf::PlaceObject {
            version: 3,
            action: swf::PlaceObjectAction::Place(7),
            depth: place.depth,
            matrix: Some(place.matrix),
            color_transform: None,
            ratio: None,
            name: None,
            clip_depth: None,
            class_name: None,
            filters: None,
            background_color: None,
            blend_mode: None,
            clip_actions: None,
            has_image: false,
            is_bitmap_cached: None,
            is_visible: None,
            amf_data: None,
        })));
    }
    let tags = vec![
        swf::Tag::DefineSprite(swf::Sprite {
            id: 1,
            num_frames: 1,
            tags: inner,
        }),
        swf::Tag::ShowFrame,
    ];
    let original = flex_swf::roundtrip::encode(
        &flex_swf::roundtrip::test_header(swf::Compression::None),
        &tags,
    )
    .unwrap();
    let mem = flex_swf::roundtrip::roundtrip_bytes(
        &original,
        &flex_swf::roundtrip::RoundTripOptions::default(),
    )
    .unwrap();
    assert_eq!(mem.reencoded, original);
}

// ---------------------------------------------------------------------------
// Java-fidelity validation (`validate_fxg`): positions and messages.
// ---------------------------------------------------------------------------

const FXG_BAD_ATTR: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect bogusAttr=\"1\"/></Graphic>";
const FXG_BAD_ELEM: &str =
    "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Blorp/><Rect/></Graphic>";
const FXG_BAD_XML: &str = "<Graphic><Rect></Graphic>";
const FXG_BAD_VER: &str =
    "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"9.9\"><Rect/></Graphic>";
const FXG_VALID_X0: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><Rect x=\"10\" y=\"10\" width=\"50\" height=\"50\"><fill><SolidColor color=\"#FF0000\" alpha=\"0.8\"/></fill></Rect></Graphic>";
const FXG_VALID_V1: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"1.0\"><Rect x=\"10\" y=\"10\" width=\"40\" height=\"40\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect><TextGraphic fontFamily=\"Verdana\"><content><p><span>v1 0</span></p></content></TextGraphic></Graphic>";

#[test]
fn fxg_validate_rejects_bad_attribute_at_start_tag_end() {
    let error = validate_fxg(FXG_BAD_ATTR.as_bytes()).expect_err("must fail");
    assert_eq!((error.line, error.col), (1, 82));
    assert_eq!(
        error.message,
        "Attribute 'bogusAttr' not supported by node 'Rect'."
    );
}

#[test]
fn fxg_validate_rejects_unknown_element_at_start_tag_end() {
    let error = validate_fxg(FXG_BAD_ELEM.as_bytes()).expect_err("must fail");
    assert_eq!((error.line, error.col), (1, 69));
    assert_eq!(
        error.message,
        "Element name 'Blorp' is unknown in FXG Version '2.0'."
    );
}

#[test]
fn fxg_validate_rejects_non_fxg_root() {
    let error = validate_fxg(FXG_BAD_XML.as_bytes()).expect_err("must fail");
    assert_eq!((error.line, error.col), (1, 10));
    assert_eq!(
        error.message,
        "<Graphic> must be the root node of an FXG document."
    );
}

#[test]
fn fxg_error_display_is_message_and_implements_error() {
    // thiserror derive (#58): Display is the localized message
    // alone (fields unchanged; adapter prefixes externally).
    let error = validate_fxg(FXG_BAD_XML.as_bytes()).expect_err("must fail");
    assert_eq!(
        error.to_string(),
        "<Graphic> must be the root node of an FXG document."
    );
    let _: &dyn std::error::Error = &error;
}

#[test]
fn fxg_validate_warns_on_major_version_drift() {
    let validation = validate_fxg(FXG_BAD_VER.as_bytes()).expect("newer major warns");
    assert_eq!(validation.version, "9.9");
    assert_eq!(validation.warnings.len(), 1);
    let warning = &validation.warnings[0];
    assert_eq!((warning.line, warning.col), (1, 61));
    assert_eq!(
        warning.message,
        "Major version of this FXG file is greater than major version supported by this compiler."
    );
}

#[test]
fn fxg_validate_accepts_corpus_shapes() {
    let validation = validate_fxg(FXG_VALID_X0.as_bytes()).expect("x0 valid");
    assert_eq!(validation.version, "2.0");
    assert!(validation.warnings.is_empty());
    let validation = validate_fxg(FXG_VALID_V1.as_bytes()).expect("v1 valid");
    assert_eq!(validation.version, "1.0");
    assert!(validation.warnings.is_empty());
}

#[test]
fn fxg_validate_accepts_definition_references() {
    let doc = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Library><Definition name=\"D1\"><Group><Rect x=\"0\" y=\"0\" width=\"20\" height=\"20\"/></Group></Definition></Library><D1 x=\"50\" y=\"50\"/></Graphic>";
    let validation = validate_fxg(doc.as_bytes()).expect("definition ref valid");
    assert!(validation.warnings.is_empty());
}
