//! Hand-authored XFL fixtures (schema: Adobe XFL DOMDocument /
//! DOMSymbolItem as published for Animate exports): (1) static shape
//! scene, (2) symbol + instance with matrix, (3) bitmap+sound media,
//! (4) omitted-attributes defaults in a loose folder package.

use flex_xfl::{ElementKind, LayerType, MediaKind, PackageEntry, SymbolType, XflPackage};
use std::io::Write as _;
use std::path::PathBuf;

pub(super) fn scratch(name: &str) -> PathBuf {
    let dir: PathBuf = {
        let mut path = crate::manifest_dir();
        path.push("..");
        path.push("..");
        path.push("target");
        path.push("tmp");
        path.push("xfl");
        path
    }
    .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub(super) fn write_zip(dir: &std::path::Path, entries: &[(&str, &[u8])]) -> PathBuf {
    let mut buf = Vec::new();
    {
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, bytes) in entries {
            writer.start_file(*name, opts).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    let path = dir.join("scene.xfl");
    std::fs::write(&path, buf).unwrap();
    path
}

const SHAPE_DOC: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008" width="800" height="600" backgroundColor="#000000" frameRate="30" currentTimeline="1">
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="Art" color="#4FFF4F"><frames>
   <DOMFrame index="0" duration="24"><elements>
    <DOMShape><edges><Edge points="0,0 10,0"/></edges><fills><FillStyle color="#FF0000"/></fills></DOMShape>
    <DOMFancyWidget foo="bar"/>
   </elements></DOMFrame>
  </frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"##;

#[test]
fn static_shape_scene_zip() {
    let dir = scratch("shape");
    let path = write_zip(&dir, &[("DOMDocument.xml", SHAPE_DOC.as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let doc = pkg.parse_document().unwrap();
    assert_eq!(doc.stage.width, 800.0);
    assert_eq!(doc.stage.height, 600.0);
    assert_eq!(doc.stage.background_color, "#000000");
    assert_eq!(doc.stage.frame_rate, 30.0);
    assert_eq!(doc.raw_attrs.get("currentTimeline").unwrap(), "1");
    let timeline = &doc.timelines[0];
    assert_eq!(timeline.name.as_deref(), Some("Main Timeline"));
    let frame = &timeline.layers[0].frames[0];
    assert_eq!((frame.index, frame.duration), (0, 24));
    assert_eq!(frame.elements.len(), 2);
    assert_eq!(frame.elements[0].kind, ElementKind::Shape);
    assert!(frame.elements[0].child_names.iter().any(|n| n == "edges"));
    assert!(frame.elements[0].child_names.iter().any(|n| n == "fills"));
    // Unknown elements are preserved with raw attrs, never dropped.
    assert_eq!(
        frame.elements[1].kind,
        ElementKind::Unknown("DOMFancyWidget".to_string())
    );
    assert_eq!(frame.elements[1].raw_attrs.get("foo").unwrap(), "bar");
}

pub(super) const SYMBOL_DOC: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008" width="550" height="400">
 <symbols><Include href="LIBRARY/Star.xml"/></symbols>
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="L1"><frames>
   <DOMFrame index="0"><elements>
    <DOMSymbolInstance libraryItemName="Star" name="starInst" symbolType="graphic"><matrix><Matrix a="1" b="0" c="0" d="1" tx="100" ty="80"/></matrix><color><Color alphaMultiplier="0.5"/></color></DOMSymbolInstance>
   </elements></DOMFrame>
  </frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"#;

pub(super) const STAR_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Star" symbolType="graphic" linkageClassName="StarAsset" linkageExportForAS="true" scaleGrid="10 10 90 90">
 <timeline><DOMTimeline name="Star"><layers><DOMLayer name="s"><frames><DOMFrame index="0"><elements><DOMShape/></elements></DOMFrame></frames></DOMLayer></layers></DOMTimeline></timeline>
</DOMSymbolItem>"#;

#[test]
fn symbol_and_instance_with_matrix_zip() {
    let dir = scratch("symbol");
    let path = write_zip(
        &dir,
        &[
            ("DOMDocument.xml", SYMBOL_DOC.as_bytes()),
            ("LIBRARY/Star.xml", STAR_XML.as_bytes()),
        ],
    );
    let pkg = XflPackage::open(&path).unwrap();
    let doc = pkg.parse_document().unwrap();
    assert_eq!(doc.symbol_includes, ["LIBRARY/Star.xml"]);
    let symbols = pkg.resolve_symbols(&doc).unwrap();
    assert_eq!(symbols.len(), 1);
    let star = &symbols[0];
    assert_eq!(star.name.as_deref(), Some("Star"));
    assert_eq!(star.symbol_type, SymbolType::Graphic);
    assert_eq!(
        star.linkage_attrs.get("linkageClassName").unwrap(),
        "StarAsset"
    );
    // The single-attr `scaleGrid` spelling is preserved raw
    // only (no evidenced lowering form); the typed corners
    // come from the four scaleGrid* attributes.
    assert_eq!(star.scale_grid_corners, None);
    assert_eq!(
        star.raw_attrs.get("scaleGrid").map(String::as_str),
        Some("10 10 90 90")
    );
    assert_eq!(star.timeline.as_ref().unwrap().layers.len(), 1);
    let frame = &doc.timelines[0].layers[0].frames[0];
    let instance = &frame.elements[0];
    assert_eq!(instance.kind, ElementKind::SymbolInstance);
    assert_eq!(instance.library_item_ref.as_deref(), Some("Star"));
    assert_eq!(instance.name.as_deref(), Some("starInst"));
    assert_eq!(instance.color.as_ref().unwrap().alpha_multiplier, Some(0.5));
    let matrix = instance.matrix.unwrap();
    assert_eq!((matrix.tx, matrix.ty), (100.0, 80.0));
    assert_eq!((matrix.a, matrix.d), (1.0, 1.0));
}

#[test]
fn symbol_scale_grid_corners_parse_typed() {
    let sym = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Grid" symbolType="movie clip" scaleGridLeft="10.5" scaleGridRight="90" scaleGridTop="5" scaleGridBottom="60">
 <timeline><DOMTimeline name="Grid"><layers><DOMLayer name="s"><frames><DOMFrame index="0"><elements><DOMShape/></elements></DOMFrame></frames></DOMLayer></layers></DOMTimeline></timeline>
</DOMSymbolItem>"#;
    let doc_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <symbols><Include href="LIBRARY/Grid.xml"/></symbols>
 <timelines><DOMTimeline name="Main"><layers><DOMLayer name="L"><frames><DOMFrame index="0"><elements/></DOMFrame></frames></DOMLayer></layers></DOMTimeline></timelines>
</DOMDocument>"#;
    let dir = scratch("symbol-grid");
    let path = write_zip(
        &dir,
        &[
            ("DOMDocument.xml", doc_xml.as_bytes()),
            ("LIBRARY/Grid.xml", sym.as_bytes()),
        ],
    );
    let pkg = XflPackage::open(&path).unwrap();
    let doc = pkg.parse_document().unwrap();
    let symbols = pkg.resolve_symbols(&doc).unwrap();
    assert_eq!(symbols[0].scale_grid_corners, Some((10.5, 90.0, 5.0, 60.0)));
    assert_eq!(
        symbols[0]
            .raw_attrs
            .get("scaleGridLeft")
            .map(String::as_str),
        Some("10.5")
    );
}

const MEDIA_DOC: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <media>
  <DOMBitmapItem name="pic.png" href="pic.png" sourceExternalFilepath="assets/pic.png"/>
  <DOMSoundItem name="loop.wav" href="loop.wav" loop="true"/>
 </media>
</DOMDocument>"#;

fn assert_entry_roundtrip(pkg: &XflPackage, entries: &[PackageEntry], name: &str, want: &[u8]) {
    let entry = entries.iter().find(|e| e.name == name).expect("entry");
    assert_eq!(entry.size, want.len() as u64, "{name} size");
    assert_eq!(pkg.read(name).unwrap(), want, "{name} bytes");
}

#[test]
fn bitmap_and_sound_items_zip() {
    let dir = scratch("media");
    let path = write_zip(
        &dir,
        &[
            ("DOMDocument.xml", MEDIA_DOC.as_bytes()),
            ("LIBRARY/pic.png", b"\x89PNG fake bytes"),
            ("bin/asset0.dat", b"bitmap payload"),
            ("bin/asset1.dat", b"sound payload!"),
        ],
    );
    let pkg = XflPackage::open(&path).unwrap();
    let doc = pkg.parse_document().unwrap();
    assert_eq!(doc.media.len(), 2);
    assert_eq!(doc.media[0].kind, MediaKind::Bitmap);
    assert_eq!(doc.media[0].name.as_deref(), Some("pic.png"));
    assert_eq!(doc.media[0].href.as_deref(), Some("pic.png"));
    assert_eq!(doc.media[0].compression_type, None);
    assert_eq!(doc.media[0].quality, None);
    assert_eq!(doc.media[1].kind, MediaKind::Sound);
    assert_eq!(doc.media[1].raw_attrs.get("loop").unwrap(), "true");
    let entries = pkg.entries().unwrap();
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"LIBRARY/pic.png"));
    assert!(names.contains(&"bin/asset0.dat"));
    assert!(names.contains(&"bin/asset1.dat"));
    // Round-trip content, not zip bytes: entry sizes match payloads
    // and reading back yields the authored bytes (zip encoding
    // choices — compression, timestamps — are not pinned).
    for (name, want) in [
        ("LIBRARY/pic.png", &b"\x89PNG fake bytes"[..]),
        ("bin/asset0.dat", &b"bitmap payload"[..]),
        ("bin/asset1.dat", &b"sound payload!"[..]),
    ] {
        assert_entry_roundtrip(&pkg, &entries, name, want);
    }
    // Negative: absent entry is an error, not an empty read.
    assert!(pkg.read("bin/absent.dat").is_err());
    assert!(!entries.iter().any(|e| e.name == "bin/absent.dat"));
}

const COMPRESSION_DOC: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <media>
  <DOMBitmapItem name="a.png" href="a.png" compressionType="jpeg" originalCompressionType="lossless" quality="75.6"/>
  <DOMBitmapItem name="b.png" href="b.png" originalCompressionType="lossless" quality="50"/>
  <DOMBitmapItem name="c.png" href="c.png" quality="not-a-number"/>
  <DOMSoundItem name="s.wav" href="s.wav" quality="90"/>
 </media>
</DOMDocument>"#;

#[test]
fn bitmap_compression_attrs_typed() {
    let dir = scratch("media-compression");
    let path = write_zip(&dir, &[("DOMDocument.xml", COMPRESSION_DOC.as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let doc = pkg.parse_document().unwrap();
    assert_eq!(doc.media.len(), 4);
    // compressionType wins over originalCompressionType.
    assert_eq!(doc.media[0].compression_type.as_deref(), Some("jpeg"));
    assert_eq!(doc.media[0].quality, Some(75.6));
    // Fallback to originalCompressionType (corpus shape).
    assert_eq!(doc.media[1].compression_type.as_deref(), Some("lossless"));
    assert_eq!(doc.media[1].quality, Some(50.0));
    // Absent type stays None; unparseable quality stays None.
    assert_eq!(doc.media[2].compression_type, None);
    assert_eq!(doc.media[2].quality, None);
    // Typed fields populate regardless of kind.
    assert_eq!(doc.media[3].compression_type, None);
    assert_eq!(doc.media[3].quality, Some(90.0));
}

const DEFAULTS_DOC: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <symbols><Include href="LIBRARY/Plain.xml"/></symbols>
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="Mask" layerType="mask"><frames/></DOMLayer>
  <DOMLayer name="Art" layerType="masked" parentLayerIndex="0"><frames><DOMFrame><elements/></DOMFrame></frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"#;

const PLAIN_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Plain">
 <timeline><layers/></timeline>
</DOMSymbolItem>"#;

const SHAPE_INTERIOR_DOC: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/">
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="Art"><frames>
   <DOMFrame index="0"><elements>
    <DOMShape>
     <matrix><Matrix tx="2.5" ty="-1.5"/></matrix>
     <fills>
      <FillStyle index="1"><SolidColor color="#FF8000" alpha="0.5"/></FillStyle>
      <FillStyle index="2"><LinearGradient spreadMethod="reflect"><matrix><Matrix a="0.5" tx="10"/></matrix><GradientEntry color="#000000" ratio="0"/><GradientEntry color="#FFFFFF" ratio="1" alpha="0.25"/></LinearGradient></FillStyle>
     </fills>
     <strokes>
      <StrokeStyle index="1"><SolidStroke scaleMode="normal" weight="2"><fill><SolidColor color="#0000FF"/></fill></SolidStroke></StrokeStyle>
     </strokes>
     <edges>
      <Edge fillStyle0="1" strokeStyle="1" edges="!0 0|100 0|100 50[100 75 50 75!50 75|0 50!0 0S2|0 0"/>
      <Edge cubics="!0 0(;1,2 3,4 5,6q0 0Q1 2q3 4);"/>
     </edges>
    </DOMShape>
   </elements></DOMFrame>
  </frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"##;

fn assert_linear_gradient(fill: &flex_xfl::FillKind) {
    match fill {
        flex_xfl::FillKind::LinearGradient {
            entries,
            matrix,
            spread_method,
            ..
        } => {
            assert_eq!(spread_method.as_deref(), Some("reflect"));
            assert_eq!(matrix.unwrap().a, 0.5);
            assert_eq!(entries.len(), 2);
            assert_eq!(entries[1].alpha, Some(0.25));
        }
        other => panic!("expected linear gradient, got {other:?}"),
    }
}

fn interior_fixture_shape(name: &str) -> flex_xfl::ShapeInterior {
    let dir = scratch(name);
    let path = write_zip(&dir, &[("DOMDocument.xml", SHAPE_INTERIOR_DOC.as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let doc = pkg.parse_document().unwrap();
    let element = &doc.timelines[0].layers[0].frames[0].elements[0];
    assert_eq!(element.kind, flex_xfl::ElementKind::Shape);
    *element.shape.clone().expect("interior")
}

#[test]
fn shape_interior_parses_paints_and_matrix() {
    let shape = interior_fixture_shape("interior-paints");
    let matrix = shape.matrix.expect("shape matrix");
    assert_eq!((matrix.tx, matrix.ty), (2.5, -1.5));
    assert_eq!(shape.fills.len(), 2);
    assert!(matches!(
        &shape.fills[0].fill,
        flex_xfl::FillKind::Solid { color, alpha }
            if color.as_deref() == Some("#FF8000") && *alpha == Some(0.5)
    ));
    assert_linear_gradient(&shape.fills[1].fill);
    assert_eq!(shape.strokes.len(), 1);
    assert_eq!(shape.strokes[0].weight, Some(2.0));
    assert!(matches!(
        &shape.strokes[0].paint,
        flex_xfl::FillKind::Solid { color, .. } if color.as_deref() == Some("#0000FF")
    ));
}

#[test]
fn shape_interior_parses_edges() {
    let shape = interior_fixture_shape("interior-edges");
    assert_eq!(shape.edges.len(), 2);
    let edge = &shape.edges[0];
    assert!(edge.decodable);
    assert_eq!(
        (edge.fill_style_0, edge.fill_style_1, edge.stroke_style),
        (1, 0, 1)
    );
    assert_eq!(edge.segments.len(), 7);
    assert!(matches!(
        edge.segments[0],
        flex_xfl::EdgeSegment::MoveTo(0.0, 0.0)
    ));
    assert!(matches!(
        edge.segments[3],
        flex_xfl::EdgeSegment::CurveTo(100.0, 75.0, 50.0, 75.0)
    ));
    // Cubics edge beside an edges edge decodes but is alternate
    // (skipped at lowering); raw string preserved.
    assert!(shape.edges[1].decodable);
    assert!(shape.edges[1].alternate);
    assert!(shape.edges[1].cubics_raw.is_some());
}

// Text-run attribute parsing is covered in `text_run.rs` with synthetic
// inputs (expectations derived from the injected attributes).

#[test]
fn omitted_attributes_default_in_loose_folder() {
    let dir = scratch("folder");
    std::fs::write(dir.join("DOMDocument.xml"), DEFAULTS_DOC).unwrap();
    std::fs::create_dir_all(dir.join("LIBRARY")).unwrap();
    std::fs::write(dir.join("LIBRARY/Plain.xml"), PLAIN_XML).unwrap();
    let pkg = XflPackage::open(&dir).unwrap();
    let doc = pkg.parse_document().unwrap();
    // Animate stage defaults when attributes are omitted.
    assert_eq!(doc.stage.width, 550.0);
    assert_eq!(doc.stage.height, 400.0);
    assert_eq!(doc.stage.background_color, "#FFFFFF");
    assert_eq!(doc.stage.frame_rate, 24.0);
    let layers = &doc.timelines[0].layers;
    assert_eq!(layers[0].layer_type, LayerType::Mask);
    assert_eq!(layers[1].layer_type, LayerType::Masked);
    assert_eq!(layers[1].parent_layer_index, Some(0));
    // Frame defaults: ordinal index, duration 1.
    let frame = &layers[1].frames[0];
    assert_eq!((frame.index, frame.duration), (0, 1));
    // Absent symbolType means movie clip.
    let symbols = pkg.resolve_symbols(&doc).unwrap();
    assert_eq!(symbols[0].symbol_type, SymbolType::MovieClip);
    let entries = pkg.entries().unwrap();
    assert!(entries.iter().any(|e| e.name == "LIBRARY/Plain.xml"));
}
