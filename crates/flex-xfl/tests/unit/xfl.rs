//! Hand-authored XFL fixtures (schema: Adobe XFL DOMDocument /
//! DOMSymbolItem as published for Animate exports): (1) static shape
//! scene, (2) symbol + instance with matrix, (3) bitmap+sound media,
//! (4) omitted-attributes defaults in a loose folder package.

use flex_xfl::{ElementKind, LayerType, MediaKind, SymbolType, XflPackage};
use std::io::Write as _;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let dir: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "..",
        "..",
        "target",
        "tmp",
        "xfl",
    ]
    .iter()
    .collect::<PathBuf>()
    .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_zip(dir: &std::path::Path, entries: &[(&str, &[u8])]) -> PathBuf {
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

const SYMBOL_DOC: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008" width="550" height="400">
 <symbols><Include href="LIBRARY/Star.xml"/></symbols>
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="L1"><frames>
   <DOMFrame index="0"><elements>
    <DOMSymbolInstance libraryItemRef="Star" symbolType="graphic"><matrix><Matrix a="1" b="0" c="0" d="1" tx="100" ty="80"/></matrix></DOMSymbolInstance>
   </elements></DOMFrame>
  </frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"#;

const STAR_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Star" symbolType="graphic" linkageClassName="StarAsset" linkageExportForAS="true" scaleGrid="10 10 90 90">
 <timeline><layers><DOMLayer name="s"><frames><DOMFrame index="0"><elements><DOMShape/></elements></DOMFrame></frames></DOMLayer></layers></timeline>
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
    assert_eq!(star.scale_grid.as_deref(), Some("10 10 90 90"));
    assert_eq!(star.timeline.as_ref().unwrap().layers.len(), 1);
    let frame = &doc.timelines[0].layers[0].frames[0];
    let instance = &frame.elements[0];
    assert_eq!(instance.kind, ElementKind::SymbolInstance);
    assert_eq!(instance.library_item_ref.as_deref(), Some("Star"));
    let matrix = instance.matrix.unwrap();
    assert_eq!((matrix.tx, matrix.ty), (100.0, 80.0));
    assert_eq!((matrix.a, matrix.d), (1.0, 1.0));
}

const MEDIA_DOC: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <media>
  <DOMBitmapItem name="pic.png" href="pic.png" sourceExternalFilepath="assets/pic.png"/>
  <DOMSoundItem name="loop.wav" href="loop.wav" loop="true"/>
 </media>
</DOMDocument>"#;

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
    assert_eq!(doc.media[1].kind, MediaKind::Sound);
    assert_eq!(doc.media[1].raw_attrs.get("loop").unwrap(), "true");
    let entries = pkg.entries().unwrap();
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"LIBRARY/pic.png"));
    assert!(names.contains(&"bin/asset0.dat"));
    assert!(names.contains(&"bin/asset1.dat"));
    let dat0 = entries.iter().find(|e| e.name == "bin/asset0.dat").unwrap();
    assert_eq!(dat0.size, 14);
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
