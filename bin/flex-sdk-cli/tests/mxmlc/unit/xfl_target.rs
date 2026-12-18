//! XFL target producer seam (Timeline §3): a package target is opened,
//! lowered and emitted through the landed registration/defs consumer.

use std::path::PathBuf;

use super::cli_basic::run_to_string;

const RECT: &str = r##"<DOMShape><fills><FillStyle index="1"><SolidColor color="#FF0000"/></FillStyle></fills><edges><Edge fillStyle0="1" edges="!0 0|100 0|100 100|0 100!0 0"/></edges></DOMShape>"##;
const WIDGET: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Widget">
 <timeline><layers><DOMLayer name="L"><frames><DOMFrame index="0" duration="1"><elements/>
  <Actionscript><script><![CDATA[trace(1);]]></script></Actionscript>
 </DOMFrame></frames></DOMLayer></layers></timeline>
</DOMSymbolItem>"#;

fn scratch() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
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
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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
