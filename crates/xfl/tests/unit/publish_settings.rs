//! `PublishSettings.xml` parsing: profiles preserved raw, the
//! settings lowering consumes typed (schema per FFDec's XFL
//! writer: `<flash_profiles>` → `<flash_profile current>` →
//! `Publish{Format,Html,Flash}Properties` element values).

use crate::xfl::{scratch, write_zip};
use ash_xfl::XflPackage;

const SETTINGS_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<flash_profiles>
 <flash_profile version="1.0" name="Default" current="true">
  <PublishFormatProperties enabled="true">
   <flash>1</flash>
   <html>1</html>
   <flashFileName>scene.swf</flashFileName>
  </PublishFormatProperties>
  <PublishHtmlProperties enabled="true">
   <Loop>1</Loop>
   <Quality>4</Quality>
  </PublishHtmlProperties>
  <PublishFlashProperties enabled="true">
   <Report>0</Report>
   <Protect>0</Protect>
   <OmitTraceActions>0</OmitTraceActions>
   <Quality>65</Quality>
   <StreamCompress>7</StreamCompress>
   <OverrideSounds>0</OverrideSounds>
   <Version>11</Version>
   <DebuggingPermitted>1</DebuggingPermitted>
   <CompressMovie>1</CompressMovie>
   <CompressionType>0</CompressionType>
   <DocumentClass>com.example.Main</DocumentClass>
   <AS3Strict>0</AS3Strict>
   <AS3Optimize>1</AS3Optimize>
   <PackagePaths>src;lib</PackagePaths>
   <AS3PackagePaths>as3src</AS3PackagePaths>
  </PublishFlashProperties>
 </flash_profile>
 <flash_profile version="1.0" name="Alt" current="false">
  <PublishFlashProperties enabled="true">
   <Quality>30</Quality>
  </PublishFlashProperties>
 </flash_profile>
</flash_profiles>"#;

fn package_with(name: &str, xml: Option<&str>) -> XflPackage {
    let dir = scratch(name);
    let entries: Vec<(&str, &[u8])> = match xml {
        Some(text) => vec![("PublishSettings.xml", text.as_bytes())],
        None => vec![("DOMDocument.xml", b"<DOMDocument/>")],
    };
    let path = write_zip(&dir, &entries);
    XflPackage::open(&path).unwrap()
}

#[test]
fn publish_settings_parse_typed_and_raw() {
    let package = package_with("publish-settings-full", Some(SETTINGS_XML));
    let settings = package
        .parse_publish_settings()
        .unwrap()
        .expect("settings present");
    assert_eq!(settings.profiles.len(), 2);
    let active = settings.active().expect("current profile");
    assert_eq!(active.name.as_deref(), Some("Default"));
    assert!(active.current);
    let format = active.format.as_ref().expect("format section");
    assert_eq!(format.flash_enabled, Some(true));
    assert_eq!(
        format.raw.get("flashFileName").map(String::as_str),
        Some("scene.swf")
    );
    assert_default_flash(active.flash.as_ref().expect("flash section"));
    assert_eq!(
        settings.profiles[1].flash.as_ref().unwrap().quality,
        Some(30)
    );
}

fn assert_default_flash(flash: &ash_xfl::PublishFlashProps) {
    assert_eq!(flash.quality, Some(65));
    assert_eq!(flash.omit_trace_actions, Some(false));
    assert!(!flash.override_sounds);
    assert_eq!(flash.compress_movie, Some(true));
    assert_eq!(flash.compression_type, Some(false));
    assert_eq!(flash.version, Some(11));
    assert_eq!(flash.debugging_permitted, Some(true));
    assert_eq!(flash.document_class.as_deref(), Some("com.example.Main"));
    assert_eq!(flash.as3_strict, Some(false));
    assert_eq!(flash.as3_optimize, Some(true));
    assert_eq!(flash.package_paths.as_deref(), Some("src;lib"));
    assert_eq!(flash.as3_package_paths.as_deref(), Some("as3src"));
    // Untyped settings survive raw for downstream owners.
    assert_eq!(
        flash.raw.get("StreamCompress").map(String::as_str),
        Some("7")
    );
    assert_eq!(flash.raw.get("Protect").map(String::as_str), Some("0"));
}

#[test]
fn publish_settings_as3_strict_flag_values() {
    // Genuine Animate profiles carry 0 (strict unchecked) or
    // 2 (strict checked, the new-document default); FFDec's
    // writer emits 2 unconditionally (XFLConverter.java:6582).
    // Bit 1 is strict mode, bit 0 warnings mode; out-of-range
    // or non-numeric text stays unparsed so owners gate it.
    let strict_of = |text: &str| {
        let xml = SETTINGS_XML.replace(
            "<AS3Strict>0</AS3Strict>",
            &format!("<AS3Strict>{text}</AS3Strict>"),
        );
        let package = package_with("publish-settings-strict", Some(&xml));
        let settings = package
            .parse_publish_settings()
            .unwrap()
            .expect("settings present");
        settings.profiles[0].flash.as_ref().unwrap().as3_strict
    };
    assert_eq!(strict_of("0"), Some(false));
    assert_eq!(strict_of("2"), Some(true));
    assert_eq!(strict_of("3"), Some(true));
    assert_eq!(strict_of("1"), Some(false));
    assert_eq!(strict_of("true"), Some(true));
    assert_eq!(strict_of("false"), Some(false));
    assert_eq!(strict_of("4"), None);
    assert_eq!(strict_of("banana"), None);
}

#[test]
fn publish_settings_write_is_pretty_and_reparses_equal() {
    // Sections and profiles indent one per line; leaf values
    // stay inline text, and the output re-parses to the same
    // typed/raw values.
    let package = package_with("publish-settings-pretty", Some(SETTINGS_XML));
    let settings = package
        .parse_publish_settings()
        .unwrap()
        .expect("settings present");
    let xml = ash_xfl::publish_settings_to_xml(&settings);
    assert!(xml.contains("\n  <flash_profile"), "xml: {xml}");
    assert!(xml.contains("<Quality>65</Quality>"), "xml: {xml}");
    let package = package_with("publish-settings-pretty-reparse", Some(&xml));
    let reparsed = package
        .parse_publish_settings()
        .unwrap()
        .expect("settings present");
    let active = reparsed.active().expect("current profile");
    assert_eq!(active.name.as_deref(), Some("Default"));
    assert_eq!(
        active.flash.as_ref().expect("flash section").quality,
        Some(65)
    );
    assert_eq!(
        active
            .format
            .as_ref()
            .expect("format section")
            .raw
            .get("flashFileName")
            .map(String::as_str),
        Some("scene.swf")
    );
}

#[test]
fn publish_settings_absent_is_none_and_malformed_errors() {
    let absent = package_with("publish-settings-absent", None);
    assert!(absent.parse_publish_settings().unwrap().is_none());
    let malformed = package_with(
        "publish-settings-malformed",
        Some("<flash_profiles><flash_profile>"),
    );
    assert!(malformed.parse_publish_settings().is_err());
}
