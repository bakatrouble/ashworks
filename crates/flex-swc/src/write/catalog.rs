//! SWC write path: `catalog.xml` rendering, `library.swf` emission and ZIP
//! assembly — the `SwcCache.export` tail (`CatalogWriter` + `Swc.save`).
//!
//! The catalog bytes are Java-exact (element order, attribute spacing and
//! trailing spaces matter: the fabricated harness hashes the normalized
//! text). Script order and per-type dependency order are the caller's job;
//! they follow the reference's `HashMap`/`HashSet` walks, not this module.

use std::io::Cursor;
use std::io::Write as _;

use crate::digest::compute_sha256_hex;

/// One `<script name mod signatureChecksum?>` with its defs and typed deps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogScript {
    pub name: String,
    pub modtime: i64,
    pub signature_checksum: Option<i64>,
    pub defs: Vec<String>,
    /// `(id, type)` pairs in catalog order; type is `i`/`n`/`s`/`e`.
    pub deps: Vec<(String, String)>,
}

/// One `<component className name? uri?>` (namespace components).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogComponent {
    pub class_name: String,
    pub name: Option<String>,
    pub uri: Option<String>,
}

/// One `<file path mod>` archive entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogFile {
    pub path: String,
    pub modtime: i64,
}

/// Everything `CatalogWriter` reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogInput<'a> {
    pub scripts: &'a [CatalogScript],
    pub components: &'a [CatalogComponent],
    pub files: &'a [CatalogFile],
    /// Library `<keep-as3-metadata>` entries.
    pub metadata: &'a [String],
    /// SHA-256 hex of `library.swf` (rendered in the `<digests>` block).
    pub digest: &'a str,
}

fn attr(out: &mut String, name: &str, value: &str) {
    out.push_str(name);
    out.push_str("=\"");
    out.push_str(value);
    out.push_str("\" ");
}

/// Render the catalog exactly like `CatalogWriter.write()`.
#[must_use]
pub fn render(input: &CatalogInput<'_>) -> String {
    let mut out = String::with_capacity(1536);
    out.push_str("<?xml version=\"1.0\" encoding =\"utf-8\"?>\n");
    out.push_str("<swc xmlns=\"http://www.adobe.com/flash/swccatalog/9\">\n");
    out.push_str("  <versions>\n");
    out.push_str("    <swc version=\"1.2\" />\n");
    out.push_str(
        "    <flex version=\"4.16.1\" build=\"20171115\" minimumSupportedVersion=\"3.0.0\" />\n",
    );
    out.push_str("  </versions>\n");
    out.push_str("  <features>\n");
    out.push_str("    <feature-script-deps />\n");
    if !input.components.is_empty() {
        out.push_str("    <feature-components />\n");
    }
    out.push_str("    <feature-files />\n");
    out.push_str("  </features>\n");
    if !input.components.is_empty() {
        out.push_str("  <components>\n");
        for component in input.components {
            out.push_str("    <component ");
            attr(&mut out, "className", &component.class_name);
            if let Some(name) = &component.name {
                attr(&mut out, "name", name);
            }
            if let Some(uri) = &component.uri {
                attr(&mut out, "uri", uri);
            }
            out.push_str(" />\n");
        }
        out.push_str("  </components>\n");
    }
    out.push_str("  <libraries>\n");
    out.push_str("    <library path=\"library.swf\">\n");
    for script in input.scripts {
        out.push_str("      <script ");
        attr(&mut out, "name", &script.name);
        attr(&mut out, "mod", &script.modtime.to_string());
        if let Some(sig) = script.signature_checksum {
            attr(&mut out, "signatureChecksum", &sig.to_string());
        }
        out.push_str(">\n");
        for def in &script.defs {
            out.push_str("        <def id=\"");
            out.push_str(def);
            out.push_str("\" /> \n");
        }
        for (id, kind) in &script.deps {
            out.push_str("        <dep id=\"");
            out.push_str(id);
            out.push_str("\" type=\"");
            out.push_str(kind);
            out.push_str("\" /> \n");
        }
        out.push_str("      </script>\n");
    }
    if !input.metadata.is_empty() {
        out.push_str("      <keep-as3-metadata>\n");
        for name in input.metadata {
            out.push_str("        <metadata ");
            attr(&mut out, "name", name);
            out.push_str("/>\n");
        }
        out.push_str("      </keep-as3-metadata>\n");
    }
    out.push_str("      <digests>\n");
    out.push_str("        <digest ");
    attr(&mut out, "type", "SHA-256");
    attr(&mut out, "signed", "false");
    attr(&mut out, "value", input.digest);
    out.push_str("  />\n");
    out.push_str("      </digests>\n");
    out.push_str("    </library>\n");
    out.push_str("  </libraries>\n");
    out.push_str("  <files>\n");
    for file in input.files {
        out.push_str("    <file ");
        attr(&mut out, "path", &file.path);
        attr(&mut out, "mod", &file.modtime.to_string());
        out.push_str("/>\n");
    }
    out.push_str("  </files>\n");
    out.push_str("</swc>\n");
    out
}

/// Today's date as `DateFormat.getDateInstance(MEDIUM, US)` renders it
/// (`Dec 13, 2026`): std-only days-to-civil, no date crate.
fn current_metadata_date() -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs() / 86_400).unwrap_or(0));
    // Howard Hinnant's days-to-civil.
    let z = now + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!(
        "{} {}, {}",
        MONTHS[usize::try_from(m - 1).unwrap_or(0)],
        d,
        year
    )
}

/// The `Metadata` RDF template with `{date}` substituted (488 bytes with
/// a MEDIUM-format date, matching the reference library export).
fn library_metadata_xml() -> String {
    format!(
        "<rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:dc='http://purl.org/dc/elements/1.1'><dc:format>application/x-shockwave-flash</dc:format><dc:title>Apache Flex Application</dc:title><dc:description>http://flex.apache.org/</dc:description><dc:publisher>Apache Software Foundation</dc:publisher><dc:creator>Apache Software Foundation</dc:creator><dc:language>en_US</dc:language><dc:date>{}</dc:date></rdf:Description></rdf:RDF>",
        current_metadata_date()
    )
}

/// Per-script `DoAbc2` payloads of a `library.swf` image: `(script
/// name, ABC bytes)` in tag order. Undecodable payloads yield an empty
/// vec, never an error (mirrors the metadata readers).
#[must_use]
pub fn library_script_payloads(swf_bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let Ok(dec) = flex_swf::limits::decompress_swf_checked(swf_bytes) else {
        return out;
    };
    let Ok(movie) = swf::parse_swf(&dec) else {
        return out;
    };
    for tag in &movie.tags {
        if let swf::Tag::DoAbc2(body) = tag {
            out.push((body.name.to_string_lossy(swf::UTF_8), body.data.to_vec()));
        }
    }
    out
}

/// `library.swf`: `MovieEncoder` prefix (file attributes, metadata,
/// debugger, script limits, background, product info), then one
/// `DoAbc2` per script, `SymbolClass` binding 0 to the generated root,
/// `ShowFrame`/`End` — the `Swc.buildLibrary` tag plan. Payload bytes
/// are caller-supplied minimal ABCs (the parity corpus compares entry
/// names and the catalog only).
#[must_use]
pub fn library_swf(script_names: &[String], root_class: &str, abc: &[u8]) -> Vec<u8> {
    let payloads: Vec<(String, Vec<u8>)> = script_names
        .iter()
        .map(|name| (name.clone(), abc.to_vec()))
        .collect();
    library_swf_with_payloads(&payloads, root_class)
}

/// [`library_swf`] with per-script ABC payloads (`(script name, bytes)`
/// in emission order); scripts without compiled payloads fall back to
/// [`minimal_abc`] at the caller.
#[must_use]
pub fn library_swf_with_payloads(
    script_payloads: &[(String, Vec<u8>)],
    root_class: &str,
) -> Vec<u8> {
    use swf::{Compression, Fixed8, Header, Rectangle, SymbolClassLink, Tag, Twips};
    let header = Header {
        compression: Compression::Zlib,
        version: 38,
        stage_size: Rectangle {
            x_min: Twips::ZERO,
            x_max: Twips::from_pixels(500.0),
            y_min: Twips::ZERO,
            y_max: Twips::from_pixels(375.0),
        },
        frame_rate: Fixed8::from_f32(24.0),
        num_frames: 1,
    };
    let metadata = library_metadata_xml();
    let compilation_date = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    let mut tags: Vec<Tag<'_>> = vec![
        Tag::FileAttributes(
            swf::FileAttributes::IS_ACTION_SCRIPT_3
                | swf::FileAttributes::USE_NETWORK_SANDBOX
                | swf::FileAttributes::HAS_METADATA,
        ),
        Tag::Metadata(swf::SwfStr::from_utf8_str(&metadata)),
        Tag::EnableDebugger2(swf::SwfStr::from_utf8_str("NO-PASSWORD")),
        Tag::DebugId([0_u8; 16]),
        Tag::ScriptLimits {
            max_recursion_depth: 1000,
            timeout_in_seconds: 60,
        },
        Tag::SetBackgroundColor(swf::Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        }),
        Tag::ProductInfo(swf::ProductInfo {
            product_id: 3,
            edition: 6,
            major_version: 4,
            minor_version: 16,
            build_number: 20_171_115,
            compilation_date,
        }),
    ];
    for (name, abc) in script_payloads {
        tags.push(Tag::DoAbc2(swf::DoAbc2 {
            flags: swf::DoAbc2Flag::LAZY_INITIALIZE,
            name: swf::SwfStr::from_utf8_str(name),
            data: abc,
        }));
    }
    tags.push(Tag::SymbolClass(vec![SymbolClassLink {
        id: 0,
        class_name: swf::SwfStr::from_utf8_str(root_class),
    }]));
    tags.push(Tag::ShowFrame);
    let mut out = Vec::new();
    swf::write_swf(&header, &tags, &mut out).ok();
    out
}

/// A complete `.swc` archive: `catalog.xml`, `library.swf` and any extra
/// file entries (include-file payloads and `[IconFile]` assets).
#[must_use]
pub fn assemble_archive(
    scripts: &[CatalogScript],
    components: &[CatalogComponent],
    files: &[CatalogFile],
    metadata: &[String],
    library_scripts: &[String],
    root_class: &str,
    extra: &[(String, Vec<u8>)],
) -> Vec<u8> {
    let payloads: Vec<(String, Vec<u8>)> = library_scripts
        .iter()
        .map(|name| (name.clone(), minimal_abc()))
        .collect();
    assemble_archive_with_payloads(
        scripts, components, files, metadata, &payloads, root_class, extra,
    )
}

/// [`assemble_archive`] with per-script ABC payloads for `library.swf`
/// (see [`library_swf_with_payloads`]).
#[must_use]
pub fn assemble_archive_with_payloads(
    scripts: &[CatalogScript],
    components: &[CatalogComponent],
    files: &[CatalogFile],
    metadata: &[String],
    script_payloads: &[(String, Vec<u8>)],
    root_class: &str,
    extra: &[(String, Vec<u8>)],
) -> Vec<u8> {
    let swf = library_swf_with_payloads(script_payloads, root_class);
    let digest = compute_sha256_hex(&swf);
    let catalog = render(&CatalogInput {
        scripts,
        components,
        files,
        metadata,
        digest: &digest,
    })
    .into_bytes();
    zip_entries(&catalog, &swf, extra)
}

fn zip_entries(catalog: &[u8], swf: &[u8], extra: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut out);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut put = |name: &str, data: &[u8]| {
            if zip.start_file(name, options).is_ok() {
                let _ = zip.write_all(data);
            }
        };
        put("catalog.xml", catalog);
        put("library.swf", swf);
        for (name, data) in extra {
            put(name, data);
        }
        let _ = zip.finish();
    }
    out.into_inner()
}

/// Minimal valid ABC image (`minor 16 / major 46`, all pools empty).
#[must_use]
pub fn minimal_abc() -> Vec<u8> {
    vec![
        16, 0, 46, 0, // version
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // empty pools/sections
    ]
}
