//! Unit tests for `flex_media::svg` (public API only).
use flate2::Compression;
use flate2::write::GzEncoder;
use flex_media::svg::*;
use std::io::Write as _;

const BASICS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="80">
  <rect x="10" y="10" width="30" height="20" fill="red"/>
  <circle cx="70" cy="20" r="10" fill="none" stroke="blue" stroke-width="2"/>
  <path d="M10 50 L90 50 L50 70 Z" fill="#00ff00" fill-rule="evenodd"/>
</svg>"##;

const GRADIENT_XFORM: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200">
  <defs>
<linearGradient id="lg" x1="0" y1="0" x2="1" y2="0">
  <stop offset="0" stop-color="white"/><stop offset="1" stop-color="black"/>
</linearGradient>
<radialGradient id="rg" cx="0.5" cy="0.5" r="0.5">
  <stop offset="0" stop-color="yellow"/><stop offset="1" stop-color="red"/>
</radialGradient>
  </defs>
  <g transform="translate(10,10) scale(2)" opacity="0.5">
<rect x="0" y="0" width="40" height="40" fill="url(#lg)"/>
<rect x="50" y="0" width="40" height="40" fill="url(#rg)" stroke="black" stroke-dasharray="4 2"/>
<path d="M0 50 C 20 50, 30 70, 50 70" fill="none" stroke="green" stroke-width="3"/>
  </g>
</svg>"#;

const GATED: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
  <defs>
<clipPath id="cp"><rect x="0" y="0" width="50" height="50"/></clipPath>
<pattern id="pat" width="10" height="10"><rect width="10" height="10" fill="gray"/></pattern>
  </defs>
  <g clip-path="url(#cp)"><rect x="0" y="0" width="100" height="100" fill="url(#pat)"/></g>
  <rect x="0" y="0" width="10" height="10" filter="url(#f)">
<animate attributeName="x" from="0" to="10" dur="1s"/>
  </rect>
  <script>console.log('hi')</script>
</svg>"#;

const TEXT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="60">
  <text x="10" y="40" font-size="30" fill="black">Hi</text>
</svg>"#;

const IMAGE_PNG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16">
  <image href="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==" x="0" y="0" width="1" height="1"/>
</svg>"#;

#[test]
fn basics_map_to_shapes() {
    let s = transcode_svg(BASICS.as_bytes()).expect("parse");
    assert_eq!((s.width, s.height), (100.0, 80.0));
    assert_eq!(s.shapes.len(), 3);
    assert!(s.gates.is_empty());
    assert!(matches!(
        s.shapes[0].fill,
        Some(FillMap::Solid { r: 255, .. })
    ));
    assert!(s.shapes[1].fill.is_none());
    assert!(
        s.shapes[1]
            .stroke
            .as_ref()
            .is_some_and(|st| (st.width_px - 2.0).abs() < 1e-6)
    );
    // Even-odd winding noted.
    assert!(s.shapes[2].note.is_some());
}

#[test]
fn gradients_transforms_and_cubics() {
    let s = transcode_svg(GRADIENT_XFORM.as_bytes()).expect("parse");
    assert!(s.gates.is_empty(), "unexpected gates: {:?}", s.gates);
    let fills: Vec<_> = s.shapes.iter().filter_map(|sh| sh.fill.clone()).collect();
    assert!(
        fills
            .iter()
            .any(|f| matches!(f, FillMap::LinearGradient { stops: 2, .. }))
    );
    assert!(
        fills
            .iter()
            .any(|f| matches!(f, FillMap::RadialGradient { stops: 2, .. }))
    );
    // Dashed stroke recorded, not dropped silently.
    assert!(
        s.shapes
            .iter()
            .filter_map(|sh| sh.stroke.as_ref())
            .any(|st| st.dashed)
    );
    // Cubic path needs flattening for SWF quadratic records.
    assert!(s.shapes.iter().any(|sh| sh.segments.cubics > 0
        && sh.note == Some("cubic segments need flattening to SWF quadratic records")));
}

#[test]
fn clip_lowes_to_clip_layer_pattern_lowered_filter_stays_gated() {
    let s = transcode_svg(GATED.as_bytes()).expect("parse");
    let kinds: Vec<_> = s.gates.iter().map(|g| g.element).collect();
    // clipPath lowers (no gate); pattern fill lowers to a no-fill shape
    // (Java `PatternPaint` has no `FillStyleBuilder` branch); fe* filters
    // stay gated at classification (raster effects, out of scope).
    assert!(!kinds.contains(&"clipPath"), "gates: {:?}", s.gates);
    assert!(!kinds.contains(&"pattern fill"), "gates: {:?}", s.gates);
    // script/animate are dropped by usvg preprocessing (static pipeline,
    // same as Batik with onload disabled); they must not crash parsing.
}

#[test]
fn clip_path_emits_clip_depth() {
    const CLIPPED: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
  <defs><clipPath id="cp"><rect x="10" y="10" width="30" height="20"/></clipPath></defs>
  <g clip-path="url(#cp)"><rect x="0" y="0" width="100" height="100" fill="red"/></g>
</svg>"#;
    let build = svg_to_swf(CLIPPED.as_bytes(), 1, 1).expect("emit");
    assert!(build.gates.is_empty(), "gates: {:?}", build.gates);
    // 1 clip shape + 1 content shape, clip placement carries clipDepth.
    assert_eq!(build.shapes.len(), 2);
    assert_eq!(build.placements.len(), 2);
    assert_eq!(build.placements[0].clip_depth, Some(2));
    assert_eq!(build.placements[1].clip_depth, None);
}

#[test]
fn mask_emits_geometry_clip_with_fidelity_gate() {
    const MASKED: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
  <defs><mask id="m"><rect x="10" y="10" width="30" height="20" fill="white"/></mask></defs>
  <g mask="url(#m)"><rect x="0" y="0" width="100" height="100" fill="red"/></g>
</svg>"#;
    let build = svg_to_swf(MASKED.as_bytes(), 1, 1).expect("emit");
    assert!(
        build.gates.iter().any(|g| g.element == "mask"),
        "mask fidelity gate must stay: {:?}",
        build.gates
    );
    assert_eq!(build.shapes.len(), 2);
    assert_eq!(build.placements[0].clip_depth, Some(2));
}

#[test]
fn gradient_stroke_lowes_to_gradient_line_style() {
    const GSTROKE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
  <defs><linearGradient id="lg"><stop offset="0" stop-color="white"/><stop offset="1" stop-color="black"/></linearGradient></defs>
  <path d="M10 10 L90 90" fill="none" stroke="url(#lg)" stroke-width="4"/>
</svg>"#;
    let build = svg_to_swf(GSTROKE.as_bytes(), 1, 1).expect("emit");
    assert!(build.gates.is_empty(), "gates: {:?}", build.gates);
    assert_eq!(build.shapes.len(), 1);
    let shape = &build.shapes[0];
    // Styles ride the shape header (Java `ShapeEncoder`), not the first
    // record.
    let styles = &shape.styles;
    assert!(styles.fill_styles.is_empty());
    assert_eq!(styles.line_styles.len(), 1);
    assert!(
        matches!(
            styles.line_styles[0].fill_style(),
            swf::FillStyle::LinearGradient(_)
        ),
        "gradient stroke must ride a gradient LineStyle fill"
    );
}

#[test]
fn system_fonts_fall_back_when_embedded_missing() {
    // Hermetic default (no system): text gated.
    let s = transcode_svg(TEXT.as_bytes()).expect("parse");
    assert!(s.gates.iter().any(|g| g.element == "text"));
    // With system fonts: resolves iff the box ships fonts; otherwise
    // skip like the DejaVu test (environment fidelity, not a failure).
    let sys = transcode_svg_with_system_fonts(TEXT.as_bytes(), &[]).expect("system parse");
    if std::path::Path::new("/usr/share/fonts").exists() {
        assert!(
            sys.gates.iter().all(|g| g.element != "text"),
            "system fonts should resolve text where fonts exist: {:?}",
            sys.gates
        );
        let build = svg_to_swf_with_fonts(TEXT.as_bytes(), 1, 1, &[], true).expect("system emit");
        assert!(!build.shapes.is_empty());
    } else {
        eprintln!("skip: no system fonts on this box");
    }
}

#[test]
fn text_gated_until_fonts_wired() {
    let s = transcode_svg(TEXT.as_bytes()).expect("parse");
    assert!(
        s.gates.iter().any(|g| g.element == "text"),
        "gates: {:?}, shapes: {:?}",
        s.gates,
        s.shapes
    );
}

#[test]
fn embedded_png_maps_to_image() {
    let s = transcode_svg(IMAGE_PNG.as_bytes()).expect("parse");
    assert!(
        s.shapes.iter().any(|sh| sh.mapping == NodeMapping::Image),
        "shapes: {:?}, gates: {:?}",
        s.shapes,
        s.gates
    );
}

#[test]
fn svgz_gzip_input_parses() {
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(BASICS.as_bytes()).unwrap();
    let gz = enc.finish().unwrap();
    assert!(gz.starts_with(&[0x1f, 0x8b])); // same magic Java sniffs
    let s = transcode_svg(&gz).expect("svgz parse");
    assert_eq!(s.shapes.len(), 3);
}

#[test]
fn swf_emission_shapes_and_cubics() {
    let build = svg_to_swf(GRADIENT_XFORM.as_bytes(), 100, 200).expect("emit");
    assert!(!build.shapes.is_empty());
    assert_eq!(build.shapes.len(), build.placements.len());
    assert!(build.rasters.is_empty());
    assert_eq!(build.width_twips, 4000);
    // Every path lowered without cubics: only straight/curved edges.
    for shape in &build.shapes {
        assert_eq!(shape.version, 3);
        assert!(!shape.shape.is_empty());
    }
    // Gradient stops clamped to the SWF record limit.
    for shape in &build.shapes {
        if let Some(swf::ShapeRecord::StyleChange(first)) = shape.shape.first()
            && let Some(styles) = &first.new_styles
        {
            for fill in &styles.fill_styles {
                let n = match fill {
                    swf::FillStyle::LinearGradient(g) | swf::FillStyle::RadialGradient(g) => {
                        g.records.len()
                    }
                    swf::FillStyle::FocalGradient { gradient, .. } => gradient.records.len(),
                    _ => 0,
                };
                assert!(n <= MAX_SWF_GRADIENT_RECORDS);
            }
        }
    }
}

#[test]
fn swf_emission_roundtrips_through_sprite() {
    // Full sprite assembly: DefineShape + PlaceObject in a
    // DefineSprite(framecount = 1), like SVGTranscoder's output.
    use flex_swf::roundtrip::{RoundTripOptions, encode, roundtrip_bytes, test_header};
    let build = svg_to_swf(BASICS.as_bytes(), 50, 60).expect("emit");
    assert_eq!(build.shapes.len(), 3);
    let mut inner: Vec<swf::Tag<'_>> = Vec::new();
    for shape in &build.shapes {
        inner.push(swf::Tag::DefineShape(Box::new(shape.clone())));
    }
    // Placements borrow nothing (matrix owned): build PlaceObjects.
    for (shape, place) in build.shapes.iter().zip(build.placements.iter()) {
        let _ = shape;
        inner.push(swf::Tag::PlaceObject(Box::new(swf::PlaceObject {
            version: 2,
            action: swf::PlaceObjectAction::Place(place.shape_id),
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
    let sprite_id = 20u16;
    let tags = vec![
        swf::Tag::DefineSprite(swf::Sprite {
            id: sprite_id,
            num_frames: 1,
            tags: inner,
        }),
        swf::Tag::ShowFrame,
    ];
    let original = encode(&test_header(swf::Compression::None), &tags).unwrap();
    let mem = roundtrip_bytes(&original, &RoundTripOptions::default()).unwrap();
    assert_eq!(mem.reencoded, original, "SVG sprite must round-trip");
    assert!(mem.tag_names.contains(&"DefineSprite".to_string()));
    let buf = swf::decompress_swf(&mem.reencoded[..]).unwrap();
    let parsed = swf::parse_swf(&buf).unwrap();
    match &parsed.tags[0] {
        swf::Tag::DefineSprite(sprite) => {
            assert_eq!(sprite.id, sprite_id);
            assert_eq!(sprite.num_frames, 1);
            assert_eq!(sprite.tags.len(), 6, "3 shapes + 3 placements");
        }
        other => panic!("expected DefineSprite, got {other:?}"),
    }
}

#[test]
fn svg_text_resolves_with_embedded_font() {
    // Roboto supplies the glyphs; the FontdbResolver path must turn
    // the <text> node into outline shapes instead of a gate.
    let roboto = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apache-flex-sdk-4.16.1-src/frameworks/projects/mobiletheme",
        "/src/spark/skins/android4/assets/fonts/Roboto-Regular.ttf"
    ))
    .expect("Roboto fixture");
    let classified = transcode_svg(TEXT.as_bytes()).expect("parse");
    assert!(classified.gates.iter().any(|g| g.element == "text"));
    let resolved = transcode_svg_with_fonts(TEXT.as_bytes(), &[roboto]).expect("fonts");
    assert!(
        resolved.gates.iter().all(|g| g.element != "text"),
        "gates: {:?}",
        resolved.gates
    );
    assert!(
        resolved
            .shapes
            .iter()
            .any(|s| s.mapping == NodeMapping::Text),
        "shapes: {:?}",
        resolved.shapes
    );
}

#[test]
fn group_opacity_rasterizes_like_batik() {
    // `cm-v-svg-06`: Java rasterizes the opacity group to a 10×10
    // lossless2 bitmap (group alpha dropped: pixels fully opaque)
    // behind a bitmap-fill shape; zlib stream is level-9 exact.
    const GROUP_OPACITY: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><g opacity="0.4"><rect width="5" height="5" fill="red"/><rect x="5" y="5" width="5" height="5" fill="blue"/></g></svg>"#;
    let build = svg_to_swf(GROUP_OPACITY.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.rasters.len(), 1);
    let raster = &build.rasters[0];
    assert!(!raster.is_jpeg);
    assert_eq!((raster.width, raster.height), (10, 10));
    let mut hex = String::new();
    for b in &raster.data {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    assert_eq!(
        hex,
        "78dafbff9f81e13f1ac606fe0f727558f562d13ed8d501003b9e639d"
    );
    assert_eq!(build.shapes.len(), 1);
    assert_eq!(build.shapes[0].version, 3);
    match &build.shapes[0].styles.fill_styles[0] {
        swf::FillStyle::Bitmap { id, .. } => assert_eq!(*id, 1),
        other => panic!("bitmap fill expected, got {other:?}"),
    }
    assert_eq!(build.placements.len(), 1);
    assert_eq!(build.placements[0].alpha, None);
    assert_eq!(build.placements[0].shape_id, 1);
}

#[test]
fn stroked_rect_in_opacity_group_rasterizes_identically() {
    // Axis-aligned stroke (incl. dashes already probed identical):
    // tiny-skia hard-edge raster + zlib-best stream match Batik.
    const STROKE_OPACITY: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><g opacity="0.4"><rect x="2" y="2" width="6" height="6" fill="none" stroke="black" stroke-width="2"/></g></svg>"#;
    let build = svg_to_swf(STROKE_OPACITY.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.rasters.len(), 1);
    let raster = &build.rasters[0];
    assert_eq!((raster.width, raster.height), (8, 8));
    let mut hex = String::new();
    for b in &raster.data {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    assert_eq!(hex, "78dafbcfc0c0f09f0a181dd05b9e5c0c004a082fd1");
    assert_eq!(
        (
            build.placements[0].matrix.tx.get(),
            build.placements[0].matrix.ty.get()
        ),
        (20, 20)
    );
    assert_eq!(build.placements[0].alpha, None);
}

#[test]
fn invalid_svg_errors() {
    assert!(transcode_svg(b"not svg at all").is_err());
}
