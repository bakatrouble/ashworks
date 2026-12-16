//! Shared fixtures for `flex-swc` unit tests: the sample `catalog.xml`,
//! a real minimal SWF encoded by Ruffle `swf` (never hand-rolled bytes),
//! in-memory `.swc` builders, and two-SWC caches for merge tests.
//!
//! Every helper drives the same public entry points production code uses
//! (`SwcArchive::from_reader`, `LibrarySwfIndex::parse`, `SwcCache::load`).

use std::io::{Cursor, Write as _};

use flex_swc::{LibrarySwfIndex, SwcCache};

/// Sample `catalog.xml` covering versions, features, one component, one
/// library (one script, defs+deps, metadata, digest) and one file entry.
pub(crate) const SAMPLE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<swc xmlns="http://www.adobe.com/flash/swccatalog/9">
  <versions>
    <swc version="1.2" />
    <flex version="4.16.1" build="20171115" minimumSupportedVersion="3.0.0" />
  </versions>
  <features>
    <feature-script-deps />
    <feature-files />
  </features>
  <components>
    <component className="mx.controls:Button" name="Button" uri="mx/controls/Button" />
  </components>
  <libraries>
    <library path="library.swf">
      <script name="mx/controls/Button" mod="1510700000000" signatureChecksum="42">
        <def id="mx.controls:Button" />
        <dep id="mx.core:UIComponent" type="i" />
        <dep id="flash.events:MouseEvent" type="s" />
      </script>
      <keep-as3-metadata>
        <metadata name="Bindable" />
      </keep-as3-metadata>
      <digests>
        <digest type="SHA-256" signed="false" value="abc123" />
      </digests>
    </library>
  </libraries>
  <files>
    <file path="docs/readme.txt" mod="1510700000000" />
  </files>
</swc>"#;

/// Canonical event sequence of a catalog document: declaration,
/// events in document order, attribute `(name, value)` pairs in
/// source order (values entity-decoded), and non-whitespace text.
/// Intra-tag spacing and inter-element whitespace are dropped, so
/// the Java-spelled and genco-spelled renderings of one catalog
/// compare equal here iff their structure is identical
/// (FLEX-32 genco respell proof).
pub(crate) fn catalog_canonical_events(xml: &str) -> Vec<String> {
    use quick_xml::events::Event;
    fn attrs<'a>(
        iter: impl Iterator<
            Item = Result<
                quick_xml::events::attributes::Attribute<'a>,
                quick_xml::events::attributes::AttrError,
            >,
        >,
    ) -> String {
        use std::fmt::Write as _;
        let mut out = String::new();
        for attr in iter {
            let attr = attr.expect("attribute parses");
            let key = attr.key.as_ref();
            let value = attr
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .expect("attribute value normalizes");
            let _ = write!(out, " {key}={value:?}");
        }
        out
    }
    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut out = Vec::new();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf).expect("catalog parses") {
            Event::Eof => break,
            Event::Decl(decl) => {
                let version = decl.version().expect("decl version parses");
                let encoding = decl
                    .encoding()
                    .map(|v| v.expect("decl encoding parses").into_owned());
                let standalone = decl
                    .standalone()
                    .map(|v| v.expect("decl standalone parses").into_owned());
                out.push(format!(
                    "decl version={version:?} encoding={encoding:?} standalone={standalone:?}"
                ));
            }
            Event::Start(e) => {
                out.push(format!(
                    "start {}{}",
                    e.name().as_ref(),
                    attrs(e.attributes().with_checks(false))
                ));
            }
            Event::Empty(e) => {
                out.push(format!(
                    "empty {}{}",
                    e.name().as_ref(),
                    attrs(e.attributes().with_checks(false))
                ));
            }
            Event::End(e) => {
                out.push(format!("end {}", e.name().as_ref()));
            }
            Event::Text(e) => {
                let text = e.xml_content(quick_xml::XmlVersion::Implicit1_0);
                if !text.trim().is_empty() {
                    out.push(format!("text {text:?}"));
                }
            }
            other => out.push(format!("other {other:?}")),
        }
        buf.clear();
    }
    out
}

/// Encode a real minimal SWF (header + `ShowFrame`) with Ruffle `swf`.
/// Never hand-roll header bytes: the 8-byte stub the old probe accepted is
/// rejected by a full load, as it should be.
pub(crate) fn fixture_swf_bytes(version: u8, compression: swf::Compression) -> Vec<u8> {
    let header = swf::Header {
        compression,
        version,
        stage_size: swf::Rectangle {
            x_min: swf::Twips::ZERO,
            x_max: swf::Twips::from_pixels(550.0),
            y_min: swf::Twips::ZERO,
            y_max: swf::Twips::from_pixels(400.0),
        },
        frame_rate: swf::Fixed8::from_f32(24.0),
        num_frames: 1,
    };
    let mut buf = Vec::new();
    swf::write_swf(&header, &[swf::Tag::ShowFrame], &mut buf).unwrap();
    buf
}

/// Build a minimal in-memory `.swc` for tests.
pub(crate) fn fixture_swc(catalog: &str, with_swf: bool) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        writer
            .start_file(
                flex_swc::CATALOG_XML,
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(catalog.as_bytes()).unwrap();
        if with_swf {
            writer
                .start_file(
                    flex_swc::LIBRARY_SWF,
                    zip::write::SimpleFileOptions::default(),
                )
                .unwrap();
            // Real minimal SWF (v9, uncompressed), encoded by Ruffle `swf`.
            writer
                .write_all(&fixture_swf_bytes(9, swf::Compression::None))
                .unwrap();
        }
        writer.finish().unwrap();
    }
    buf.into_inner()
}

/// Minimal SWF index: one named DoABC2, one SymbolClass, one frame label.
pub(crate) fn fixture_index() -> LibrarySwfIndex {
    let abc = vec![0x10, 0x00, 0x2e, 0x00];
    let header = swf::Header {
        compression: swf::Compression::None,
        version: 10,
        stage_size: swf::Rectangle {
            x_min: swf::Twips::ZERO,
            x_max: swf::Twips::from_pixels(550.0),
            y_min: swf::Twips::ZERO,
            y_max: swf::Twips::from_pixels(400.0),
        },
        frame_rate: swf::Fixed8::from_f32(24.0),
        num_frames: 1,
    };
    let tags = vec![
        swf::Tag::DoAbc2(swf::DoAbc2 {
            flags: swf::DoAbc2Flag::empty(),
            name: swf::SwfStr::from_bytes(b"mx/controls/Button"),
            data: &abc,
        }),
        swf::Tag::SymbolClass(vec![swf::SymbolClassLink {
            id: 1,
            class_name: swf::SwfStr::from_bytes(b"mx.controls.Button"),
        }]),
        swf::Tag::FrameLabel(swf::FrameLabel {
            label: swf::SwfStr::from_bytes(b"Frame1"),
            is_anchor: false,
        }),
        swf::Tag::ShowFrame,
    ];
    let mut buf = Vec::new();
    swf::write_swf(&header, &tags, &mut buf).unwrap();
    LibrarySwfIndex::parse(&buf).unwrap()
}

/// Two SWCs defining the same def with different modtimes; the newer one
/// must win regardless of assignment order.
pub(crate) fn fixture_cache(tag: &str) -> (SwcCache, String, String) {
    fn swc_bytes(script: &str, def: &str, modtime: i64) -> Vec<u8> {
        let catalog = format!(
            "<swc><versions><swc version=\"1.2\" /></versions>\
             <libraries><library path=\"library.swf\">\
             <script name=\"{script}\" mod=\"{modtime}\"><def id=\"{def}\" />\
             </script></library></libraries></swc>"
        );
        let mut buf = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default();
            writer.start_file(flex_swc::CATALOG_XML, opts).unwrap();
            writer.write_all(catalog.as_bytes()).unwrap();
            writer.start_file(flex_swc::LIBRARY_SWF, opts).unwrap();
            writer
                .write_all(&fixture_swf_bytes(10, swf::Compression::Zlib))
                .unwrap();
            writer.finish().unwrap();
        }
        buf.into_inner()
    }
    let dir = std::env::temp_dir().join(format!("flex_swc_ctx_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let old = dir.join("old.swc");
    let new = dir.join("new.swc");
    std::fs::write(&old, swc_bytes("a/B", "a.B", 100)).unwrap();
    std::fs::write(&new, swc_bytes("a/B", "a.B", 200)).unwrap();
    let mut cache = SwcCache::new();
    let low = cache.load(&old).unwrap();
    let high = cache.load(&new).unwrap();
    (cache, low, high)
}
