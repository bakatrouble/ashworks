//! `motionObjectXML`/`AnimationCore` parse pins: typed
//! properties, bezier keyframe handles as (time,value)
//! points, TimeMaps, and Settings; malformed payloads
//! parse to `None`.

use super::xfl::{scratch, write_zip};
use flex_xfl::XflPackage;

const DOC: &str = r#"<?xml version="1.0" encoding="utf-8"?>
 <DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
  <timelines><DOMTimeline name="Main"><layers><DOMLayer name="L"><frames>
   <DOMFrame index="0" duration="4" tweenType="motion object">
    <elements><DOMSymbolInstance libraryItemName="Ball"/></elements>
    <motionObjectXML><AnimationCore TimeScale="24000" Version="1" duration="5000">
     <TimeMap strength="50" type="Quadratic"/>
     <metadata><Settings orientToPath="0" xformPtXOffsetPct="0" xformPtYOffsetPct="0" xformPtZOffsetPixels="0"/></metadata>
     <PropertyContainer id="headContainer">
      <PropertyContainer id="Basic_Motion">
       <Property id="Motion_X" enabled="1" readonly="0" visible="1" ignoreTimeMap="0" TimeMapIndex="0">
        <Keyframe timevalue="0" roving="0" anchor="0,0" previous="0,0" next="1000,10"/>
        <Keyframe timevalue="4000" roving="0" anchor="0,40" previous="-1000,30" next="0,40"/>
       </Property>
      </PropertyContainer>
     </PropertyContainer>
    </AnimationCore></motionObjectXML>
   </DOMFrame>
  </frames></DOMLayer></layers></DOMTimeline></timelines>
 </DOMDocument>"#;

#[test]
fn color_golden_keyframes_parse() {
    // FFDec writeKeys color form: Keyframe value=
    // "0xAARRGGBB" (no anchor points). Parse carries
    // the packed golden per keyframe.
    let doc = DOC.replace(
        "<PropertyContainer id=\"Basic_Motion\">",
        "<PropertyContainer id=\"Filters\"><PropertyContainer id=\"Glow_Filter\">\
         <Property id=\"Glow_Color\" enabled=\"1\" ignoreTimeMap=\"1\">\
          <Keyframe timevalue=\"0\" roving=\"0\" value=\"0xFFFF0000\"/>\
          <Keyframe timevalue=\"4000\" roving=\"0\" value=\"0xFF00FF00\"/>\
         </Property></PropertyContainer></PropertyContainer>\
         <PropertyContainer id=\"Basic_Motion\">",
    );
    let dir = scratch("motion-color-golden");
    let path = write_zip(&dir, &[("DOMDocument.xml", doc.as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let parsed = pkg.parse_document().unwrap();
    let frame = &parsed.timelines[0].layers[0].frames[0];
    let mo = frame.motion_object.as_ref().expect("motion object parses");
    let prop = mo
        .properties
        .iter()
        .find(|p| p.id == "Glow_Color")
        .expect("color prop present");
    assert_eq!(prop.keyframes.len(), 2);
    assert_eq!(prop.keyframes[0].color_value, Some(0xFFFF_0000));
    assert_eq!(prop.keyframes[1].color_value, Some(0xFF00_FF00));
}

#[test]
fn motion_object_parses_typed_properties_and_timemaps() {
    let dir = scratch("motion-object");
    let path = write_zip(&dir, &[("DOMDocument.xml", DOC.as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let doc = pkg.parse_document().unwrap();
    let frame = &doc.timelines[0].layers[0].frames[0];
    assert_eq!(frame.tween_type.as_deref(), Some("motion object"));
    let mo = frame.motion_object.as_ref().expect("motion object parses");
    assert_eq!(mo.time_scale, 24000.0);
    assert_eq!(mo.duration, 5000.0);
    assert_eq!(mo.time_maps.len(), 1);
    assert_eq!(mo.time_maps[0].strength, 50);
    assert_eq!(mo.time_maps[0].type_name, "Quadratic");
    assert_eq!(mo.properties.len(), 1);
    let prop = &mo.properties[0];
    assert_eq!(prop.id, "Motion_X");
    assert!(prop.enabled);
    assert_eq!(prop.ignore_time_map, Some(false));
    assert_eq!(prop.time_map_index, Some(0));
    assert_eq!(prop.keyframes.len(), 2);
    assert_eq!(
        (
            prop.keyframes[0].time,
            prop.keyframes[0].anchor,
            prop.keyframes[0].next
        ),
        (0.0, 0.0, (1000.0, 10.0))
    );
    assert_eq!(prop.keyframes[1].previous, (-1000.0, 30.0));
}

#[test]
fn malformed_motion_object_parses_to_none() {
    let bad = DOC.replace("anchor=\"0,40\"", "anchor=\"bogus\"");
    let dir = scratch("motion-object-bad");
    let path = write_zip(&dir, &[("DOMDocument.xml", bad.as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let doc = pkg.parse_document().unwrap();
    assert!(
        doc.timelines[0].layers[0].frames[0].motion_object.is_none(),
        "malformed keyframe points the whole payload to None"
    );
}
