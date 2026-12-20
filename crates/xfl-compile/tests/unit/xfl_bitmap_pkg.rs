//! Package-path bitmap tests: real DOMDocument.xml packages
//! through `lower_document_with_package{,_and_generator}` —
//! JPEG3-vs-lossless choice split and the EyeMakeup-shaped
//! lossless end-to-end (dedup, byte-equal pixels).

use flate2::read::ZlibDecoder;
use std::io::Read as _;

const PNG_2X2: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0,
    0, 0, 114, 182, 13, 36, 0, 0, 0, 19, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 31, 12,
    129, 52, 8, 52, 0, 0, 73, 73, 9, 120, 40, 160, 219, 119, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66,
    96, 130,
];

#[test]
fn package_path_jpeg_and_lossless_end_to_end() {
    // Real package path: jpeg + lossless items, both instance
    // reference forms (libraryItemName / bitmapItemRef).
    let dir = std::env::temp_dir().join(format!(
        "flex-media-bitmap-{}-{}",
        std::process::id(),
        "pkgjpeg"
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("photo.png"), PNG_2X2).unwrap();
    std::fs::write(dir.join("flat.png"), PNG_2X2).unwrap();
    let doc_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <media>
  <DOMBitmapItem name="photo.png" href="photo.png" compressionType="jpeg" quality="50"/>
  <DOMBitmapItem name="flat.png" href="flat.png" originalCompressionType="lossless" quality="50"/>
 </media>
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="L1"><frames><DOMFrame index="0" duration="1"><elements>
   <DOMBitmapInstance libraryItemName="photo.png"/>
  </elements></DOMFrame></frames></DOMLayer>
  <DOMLayer name="L2"><frames><DOMFrame index="0" duration="1"><elements>
   <DOMBitmapInstance bitmapItemRef="flat.png"/>
  </elements></DOMFrame></frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"#;
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    let tags = flex_xfl_compile::lower_document_with_package(&doc, &[], &package).expect("lowered");
    let jpeg3 = tags.iter().find_map(|t| match t {
        swf::Tag::DefineBitsJpeg3(b) => Some(b),
        _ => None,
    });
    let jpeg3 = jpeg3.expect("DefineBitsJpeg3 for jpeg item");
    assert_eq!(jpeg3.version, 3);
    assert_eq!(jpeg3.deblocking, swf::Fixed8::ZERO);
    assert_eq!(&jpeg3.data[..2], &[0xFF, 0xD8], "JPEG SOI");
    // Lossless control byte-identical to the direct transcode.
    let asset = flex_media::transcode_png(PNG_2X2).unwrap();
    let expect = flex_media::zlib_compress_best(&asset.argb);
    let lossless = tags.iter().find_map(|t| match t {
        swf::Tag::DefineBitsLossless(b) => Some(b),
        _ => None,
    });
    let lossless = lossless.expect("DefineBitsLossless for control");
    assert_eq!(lossless.version, 2);
    assert_eq!(lossless.format, swf::BitmapFormat::Rgb32);
    assert_eq!((lossless.width, lossless.height), (2, 2));
    assert_eq!(lossless.data, expect.as_slice());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn eyemakeup_shaped_lossless_package_end_to_end() {
    // Corpus shape (lossless/50): dedup + byte-equal pixels.
    let dir = std::env::temp_dir().join(format!(
        "flex-media-bitmap-{}-{}",
        std::process::id(),
        "eyemakeupshape"
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("shade.png"), PNG_2X2).unwrap();
    let inst = r#"<DOMBitmapInstance libraryItemName="shade.png"/>"#;
    let layer = |name: &str| {
        format!(
            r#"<DOMLayer name="{name}"><frames><DOMFrame index="0" duration="1"><elements>{inst}</elements></DOMFrame></frames></DOMLayer>"#
        )
    };
    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <media><DOMBitmapItem name="shade.png" href="shade.png" originalCompressionType="lossless" quality="50"/></media>
 <timelines><DOMTimeline name="Main Timeline"><layers>{}</layers></DOMTimeline></timelines>
</DOMDocument>"#,
        [layer("L1"), layer("L2")].concat()
    );
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    let tags = flex_xfl_compile::lower_document_with_package(&doc, &[], &package).expect("lowered");
    let chars: Vec<_> = tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineBitsLossless(b) => Some(b),
            _ => None,
        })
        .collect();
    assert_eq!(chars.len(), 1, "duplicate instances dedup to one char");
    assert_eq!(
        (chars[0].version, chars[0].width, chars[0].height),
        (2, 2, 2)
    );
    assert_eq!(chars[0].format, swf::BitmapFormat::Rgb32);
    let asset = flex_media::transcode_png(PNG_2X2).unwrap();
    let mut inflated = Vec::new();
    ZlibDecoder::new(chars[0].data)
        .read_to_end(&mut inflated)
        .expect("pixels inflate");
    assert_eq!(inflated, asset.argb, "pixels byte-equal source decode");
    // Generator path: scriptless document never invokes.
    let calls = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let seen = calls.clone();
    let generator: flex_xfl_compile::TimelineGenerator<'_> = Box::new(move |_| {
        seen.set(seen.get() + 1);
        Some(vec![1])
    });
    let (tags2, classes) =
        flex_xfl_compile::lower_document_with_package_and_generator(&doc, &[], &package, generator)
            .expect("lowered");
    assert_eq!(calls.get(), 0);
    assert!(classes.is_empty());
    assert_eq!(
        tags2
            .iter()
            .filter(|t| matches!(t, swf::Tag::DefineBitsLossless(_)))
            .count(),
        1
    );
    let _ = std::fs::remove_dir_all(&dir);
}
