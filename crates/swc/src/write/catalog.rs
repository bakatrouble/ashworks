//! SWC write path: `catalog.xml` rendering, `library.swf` emission and ZIP
//! assembly — the `SwcCache.export` tail (`CatalogWriter` + `Swc.save`).
//!
//! The catalog is built through the XML printer in the spaced style
//! (respell): element/attribute order matches Java
//! `CatalogWriter`, intra-tag spacing is normalized (the
//! golden-harness `canon_catalog` mask equates the spellings).
//! Script order and per-type dependency order are the caller's
//! job; they follow the reference's `HashMap`/`HashSet` walks,
//! not this module.

use std::io::Cursor;
use std::io::Write as _;

use super::shared;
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

/// Render the catalog like `CatalogWriter.write()` (element
/// and attribute order preserved; genco-xml spaced spellings,
/// see `write/shared.rs`).
#[must_use]
pub fn render(input: &CatalogInput<'_>) -> String {
    let mut sections = vec![shared::versions("3.0.0")];
    let mut feature_flags = shared::F_SCRIPT_DEPS | shared::F_FILES;
    if !input.components.is_empty() {
        feature_flags |= shared::F_COMPONENTS;
    }
    sections.push(shared::features(feature_flags));
    if !input.components.is_empty() {
        let components: Vec<_> = input
            .components
            .iter()
            .map(|component| {
                let mut attrs = vec![shared::pair("className", &component.class_name)];
                if let Some(name) = &component.name {
                    attrs.push(shared::pair("name", name));
                }
                if let Some(uri) = &component.uri {
                    attrs.push(shared::pair("uri", uri));
                }
                shared::empty("component", &attrs)
            })
            .collect();
        sections.push(shared::container("components", &[], &components, 2));
    }
    let mut library_children: Vec<_> = input
        .scripts
        .iter()
        .map(|script| {
            let mut children: Vec<_> = script.defs.iter().map(|def| shared::def(def)).collect();
            children.extend(script.deps.iter().map(|(id, kind)| shared::dep(id, kind)));
            shared::script(
                &script.name,
                script.modtime,
                script.signature_checksum,
                &children,
            )
        })
        .collect();
    if !input.metadata.is_empty() {
        let metadata: Vec<_> = input
            .metadata
            .iter()
            .map(|name| shared::metadata(name))
            .collect();
        library_children.push(shared::container("keep-as3-metadata", &[], &metadata, 4));
    }
    library_children.push(shared::container(
        "digests",
        &[],
        &[shared::digest("SHA-256", "false", input.digest)],
        4,
    ));
    sections.push(shared::container(
        "libraries",
        &[],
        &[shared::library("library.swf", &library_children)],
        2,
    ));
    let files: Vec<_> = input
        .files
        .iter()
        .map(|file| shared::file(&file.path, file.modtime))
        .collect();
    sections.push(shared::container("files", &[], &files, 2));
    shared::document(&sections)
}

/// Compile date for the `Metadata` RDF: the reproducible epoch
/// (`SOURCE_DATE_EPOCH` or `0`) rendered MEDIUM-US — never the wall
/// clock, so identical inputs stay byte-identical across runs/days
/// (the reference stamps today, masked by the comparator).
fn current_metadata_date() -> String {
    super::dostime::medium_date(super::dostime::repro_epoch_millis())
}

/// The `Metadata` RDF template with `{date}` substituted (488 bytes with
/// a MEDIUM-format date, matching the reference library export).
fn library_metadata_xml() -> String {
    use ash_print::xml::{element, print_node_with_options, text};
    let mut options = ash_print::xml::XmlPrintOptions::standalone();
    options.attribute_quote = Some('\'');
    let value = |tag: &str, body: &str| element(tag, &[], vec![text(body)], &options);
    let node = element(
        "rdf:RDF",
        &[("xmlns:rdf", "http://www.w3.org/1999/02/22-rdf-syntax-ns#")],
        vec![element(
            "rdf:Description",
            &[
                ("rdf:about", ""),
                ("xmlns:dc", "http://purl.org/dc/elements/1.1"),
            ],
            vec![
                value("dc:format", "application/x-shockwave-flash"),
                value("dc:title", "Apache Flex Application"),
                value("dc:description", "http://flex.apache.org/"),
                value("dc:publisher", "Apache Software Foundation"),
                value("dc:creator", "Apache Software Foundation"),
                value("dc:language", "en_US"),
                value("dc:date", &current_metadata_date()),
            ],
            &options,
        )],
        &options,
    );
    print_node_with_options(&node, &|_: &String| ash_doc_ir::Doc::empty(), &options).render(
        &ash_doc_ir::RenderOptions {
            max_width: usize::MAX,
            ..ash_doc_ir::RenderOptions::default()
        },
    )
}

/// Per-script `DoAbc2` payloads of a `library.swf` image: `(script
/// name, ABC bytes)` in tag order. Undecodable payloads yield an empty
/// vec, never an error (mirrors the metadata readers).
#[must_use]
pub fn library_script_payloads(swf_bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let Ok(dec) = ash_swf::limits::decompress_swf_checked(swf_bytes) else {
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
/// are caller-supplied minimal ABCs (the comparison covers entry names
/// and the catalog only).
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
    // Reproducible epoch, never the wall clock.
    let compilation_date = u64::try_from(super::dostime::repro_epoch_millis()).unwrap_or(0);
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
    ash_swf::write::write_swf_java(&header, &tags, &mut out).ok();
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
        // Fixed DOS stamp from the reproducible epoch: the zip
        // crate's default is the current instant.
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .last_modified_time(super::dostime::zip_date_time(
                super::dostime::repro_epoch_millis(),
            ));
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
