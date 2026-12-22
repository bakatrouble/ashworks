//! XFL target producer seam (Timeline §3): a package target is opened,
//! lowered and emitted through the landed registration/defs consumer.

use std::path::PathBuf;

use super::cli_basic::run_to_string;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

const RECT: &str = r##"<DOMShape><fills><FillStyle index="1"><SolidColor color="#FF0000"/></FillStyle></fills><edges><Edge fillStyle0="1" edges="!0 0|100 0|100 100|0 100!0 0"/></edges></DOMShape>"##;
const WIDGET: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Widget">
 <timeline><layers><DOMLayer name="L"><frames><DOMFrame index="0" duration="1"><elements/>
  <Actionscript><script><![CDATA[trace(1);]]></script></Actionscript>
 </DOMFrame></frames></DOMLayer></layers></timeline>
</DOMSymbolItem>"#;

fn scratch() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-xfl-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

#[test]
fn xfl_target_emits_timeline_registration_and_defs() {
    let dir = scratch();
    let package = dir.join("RegPkg.xfl");
    std::fs::create_dir_all(package.join("LIBRARY")).expect("package dir");
    let doc = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <symbols><Include href="LIBRARY/Widget.xml"/></symbols>
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="L"><frames><DOMFrame index="0" duration="1">
   <elements><DOMSymbolInstance libraryItemName="Widget" name="stats"/></elements>
   <Actionscript><script><![CDATA[stop();]]></script></Actionscript>
  </DOMFrame></frames></DOMLayer>
  <DOMLayer name="Shapes"><frames><DOMFrame index="0" duration="1"><elements>RECT</elements></DOMFrame></frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"#
        .replace("RECT", RECT);
    std::fs::write(package.join("DOMDocument.xml"), doc).expect("DOMDocument.xml");
    std::fs::write(package.join("LIBRARY/Widget.xml"), WIDGET).expect("Widget.xml");
    let output = dir.join("output.swf");
    let fixture = golden_harness::corpus::manifest_dir()
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml");
    let args = [
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture.to_string_lossy().into_owned(),
        "-output".to_string(),
        output.to_string_lossy().into_owned(),
        package.to_string_lossy().into_owned(),
    ];
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let (code, _, err) = run_to_string(&refs);
    assert_eq!(code, 0, "stderr was: {err}");

    let bytes = std::fs::read(&output).expect("output.swf");
    let buf = swf::decompress_swf(&bytes[..]).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let doabcs: Vec<String> = movie
        .tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::DoAbc2(d) => Some(String::from_utf8_lossy(d.name.as_bytes()).into_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(doabcs, vec!["frame1", "Widget"]);
    let links: Vec<(u16, String)> = movie
        .tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::SymbolClass(links) => Some(
                links
                    .iter()
                    .map(|link| {
                        (
                            link.id,
                            String::from_utf8_lossy(link.class_name.as_bytes()).into_owned(),
                        )
                    })
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(
        links,
        vec![
            (101, "Widget".to_string()),
            (0, "RegPkg_fla.MainTimeline".to_string()),
        ]
    );
    let sprite_ids: Vec<u16> = movie
        .tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::DefineSprite(sprite) => Some(sprite.id),
            _ => None,
        })
        .collect();
    assert!(sprite_ids.contains(&101), "sprite ids: {sprite_ids:?}");
}

/// Character ids of top-level defines plus every nested
/// placement reference, for uniqueness/resolution checks.
fn char_audit(tags: &[swf::Tag<'_>]) -> (Vec<u16>, Vec<u16>) {
    fn define_id(tag: &swf::Tag<'_>) -> Option<u16> {
        let id = match tag {
            swf::Tag::DefineBits { id, .. } | swf::Tag::DefineBitsJpeg2 { id, .. } => *id,
            swf::Tag::DefineBitsJpeg3(bits) => bits.id,
            swf::Tag::DefineBitsLossless(bits) => bits.id,
            swf::Tag::DefineButton(button) | swf::Tag::DefineButton2(button) => button.id,
            swf::Tag::DefineEditText(text) => text.id(),
            swf::Tag::DefineFont(font) => font.id,
            swf::Tag::DefineFont2(font) => font.id,
            swf::Tag::DefineShape(shape) => shape.id,
            swf::Tag::DefineSound(sound) => sound.id,
            swf::Tag::DefineSprite(sprite) => sprite.id,
            swf::Tag::DefineText(text) | swf::Tag::DefineText2(text) => text.id,
            _ => return None,
        };
        Some(id)
    }
    fn placement_refs(tags: &[swf::Tag<'_>], refs: &mut Vec<u16>) {
        for tag in tags {
            match tag {
                swf::Tag::DefineSprite(sprite) => placement_refs(&sprite.tags, refs),
                swf::Tag::PlaceObject(place) => match place.action {
                    swf::PlaceObjectAction::Place(id) | swf::PlaceObjectAction::Replace(id) => {
                        refs.push(id);
                    }
                    swf::PlaceObjectAction::Modify | swf::PlaceObjectAction::None => {}
                },
                _ => {}
            }
        }
    }
    let defines: Vec<u16> = tags.iter().filter_map(define_id).collect();
    let mut refs = Vec::new();
    placement_refs(tags, &mut refs);
    (defines, refs)
}

/// Write the 120-graphics-plus-Holder package under `dir`.
fn many_symbol_package(dir: &std::path::Path) -> PathBuf {
    use std::fmt::Write as _;
    let package = dir.join("ManyPkg.xfl");
    std::fs::create_dir_all(package.join("LIBRARY")).expect("package dir");
    let mut includes = String::new();
    let mut instances = String::new();
    for i in 0..120u32 {
        let name = format!("G{i}");
        let _ = write!(includes, r#"<Include href="LIBRARY/{name}.xml"/>"#);
        let _ = write!(
            instances,
            r#"<DOMSymbolInstance libraryItemName="{name}"/>"#
        );
        let shape = RECT.replace("#FF0000", &format!("#{i:06X}"));
        let xml = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="{name}" symbolType="graphic">
 <timeline><layers><DOMLayer name="L"><frames><DOMFrame index="0" duration="1"><elements>{shape}</elements></DOMFrame></frames></DOMLayer></layers></timeline>
</DOMSymbolItem>"#
        );
        std::fs::write(package.join("LIBRARY").join(format!("{name}.xml")), xml)
            .expect("symbol xml");
    }
    includes.push_str(r#"<Include href="LIBRARY/Holder.xml"/>"#);
    let holder = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Holder" symbolType="movieclip">
 <timeline><layers><DOMLayer name="L"><frames><DOMFrame index="0" duration="1"><elements>{instances}</elements></DOMFrame></frames></DOMLayer></layers></timeline>
</DOMSymbolItem>"#
    );
    std::fs::write(package.join("LIBRARY/Holder.xml"), holder).expect("holder xml");
    let doc = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <symbols>{includes}</symbols>
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="L"><frames><DOMFrame index="0" duration="1">
   <elements><DOMSymbolInstance libraryItemName="Holder" name="holder"/></elements>
   <Actionscript><script><![CDATA[stop();]]></script></Actionscript>
  </DOMFrame></frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"#
    );
    std::fs::write(package.join("DOMDocument.xml"), doc).expect("DOMDocument.xml");
    package
}

/// Over the sprite-renumber base (101): 120 graphic symbols
/// nested in one MovieClip lower to 241 defines whose lowered
/// ids cross 101. The emitted SWF must define every id once
/// and resolve every placement (renumbering sprites alone
/// collided with shapes and dangled nested placements).
#[test]
fn xfl_target_ids_unique_and_placements_resolve_past_sprite_base() {
    let dir = scratch();
    let package = many_symbol_package(&dir);
    let output = dir.join("output.swf");
    let fixture = golden_harness::corpus::manifest_dir()
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml");
    let args = [
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture.to_string_lossy().into_owned(),
        "-output".to_string(),
        output.to_string_lossy().into_owned(),
        package.to_string_lossy().into_owned(),
    ];
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let (code, _, err) = run_to_string(&refs);
    assert_eq!(code, 0, "stderr was: {err}");

    let bytes = std::fs::read(&output).expect("output.swf");
    let buf = swf::decompress_swf(&bytes[..]).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let (defines, placement_refs) = char_audit(&movie.tags);
    assert!(
        defines.len() > 101,
        "fixture must cross the sprite base: {} defines",
        defines.len()
    );
    let unique: std::collections::HashSet<u16> = defines.iter().copied().collect();
    assert_eq!(
        unique.len(),
        defines.len(),
        "duplicate character ids in {defines:?}"
    );
    for reference in &placement_refs {
        assert!(
            unique.contains(reference),
            "placement references undefined character {reference}"
        );
    }
    let sprite_ids: Vec<u16> = movie
        .tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::DefineSprite(sprite) => Some(sprite.id),
            _ => None,
        })
        .collect();
    assert_eq!(sprite_ids.first(), Some(&101), "sprites: {sprite_ids:?}");
    let holder_placements = movie
        .tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::DefineSprite(sprite) => Some(
                sprite
                    .tags
                    .iter()
                    .filter(|nested| matches!(nested, swf::Tag::PlaceObject(_)))
                    .count(),
            ),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    assert_eq!(holder_placements, 120, "Holder nested placements");
}
