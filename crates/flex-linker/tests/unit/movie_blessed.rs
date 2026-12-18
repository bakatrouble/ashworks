//! Blessed tag-sequence echo tests.
use flex_linker::link::minimal_abc_bytes;
use flex_linker::movie::{
    FLEX_BUILD_NUMBER, FlexExport, FlexFrame, FlexMovieConfig, FlexMovieSpec, FlexSymbol,
    emit_movie,
};
/// Echoed per-frame ABC: blessed name + lazy flag, stub payload.
struct EchoAbc {
    name: String,
    lazy: bool,
}

struct EchoFrame<'a> {
    label: Option<String>,
    label_is_anchor: bool,
    defines: Vec<swf::Tag<'a>>,
    exports: Vec<FlexExport>,
    fonts: Vec<swf::Tag<'a>>,
    abcs: Vec<EchoAbc>,
    symbols: Vec<FlexSymbol>,
    top: Option<String>,
    controls: Vec<swf::Tag<'a>>,
}

fn is_font_tag(tag: &swf::Tag<'_>) -> bool {
    matches!(
        tag,
        swf::Tag::DefineFont(_)
            | swf::Tag::DefineFont2(_)
            | swf::Tag::DefineFont4(_)
            | swf::Tag::DefineFontInfo(_)
            | swf::Tag::DefineFontAlignZones { .. }
            | swf::Tag::DefineFontName { .. }
    )
}

/// Movie-level prefix knobs recovered from the blessed tag stream
/// (everything up to the first frame tag).
///
/// Four flags because `MovieEncoder` reads four independent header/tag
/// switches here (network sandbox, debugger, telemetry, metadata).
#[allow(
    clippy::struct_excessive_bools,
    reason = "mirrors the four independent MovieEncoder prefix switches (network, debug, telemetry, metadata)"
)]
struct EchoPrefix {
    use_network: bool,
    debug: bool,
    telemetry: bool,
    metadata: bool,
    script_limits: Option<(u16, u16)>,
    background: (u8, u8, u8),
    product_build: u64,
}

#[allow(
    clippy::elidable_lifetime_names,
    reason = "the shared lifetime ties the returned tags to the moved-in buffer; elision would split them"
)]
fn echo_prefix<'a>(tags: Vec<swf::Tag<'a>>) -> (EchoPrefix, Vec<swf::Tag<'a>>) {
    let mut movie_tags = tags.into_iter();
    let mut prefix = EchoPrefix {
        use_network: false,
        debug: false,
        telemetry: false,
        metadata: false,
        script_limits: None,
        background: (0xFF, 0xFF, 0xFF),
        product_build: FLEX_BUILD_NUMBER,
    };
    let mut rest: Vec<swf::Tag<'_>> = Vec::new();
    for tag in movie_tags.by_ref() {
        match tag {
            swf::Tag::FileAttributes(f) => {
                prefix.use_network = f.contains(swf::FileAttributes::USE_NETWORK_SANDBOX);
            }
            swf::Tag::EnableTelemetry { .. } => prefix.telemetry = true,
            swf::Tag::Metadata(_) => prefix.metadata = true,
            swf::Tag::EnableDebugger(_) => prefix.debug = true,
            swf::Tag::ScriptLimits {
                max_recursion_depth,
                timeout_in_seconds,
            } => prefix.script_limits = Some((max_recursion_depth, timeout_in_seconds)),
            swf::Tag::SetBackgroundColor(c) => prefix.background = (c.r, c.g, c.b),
            swf::Tag::ProductInfo(p) => prefix.product_build = p.build_number,
            other => {
                rest.push(other);
                break;
            }
        }
    }
    rest.extend(movie_tags);
    (prefix, rest)
}

/// Fold one frame-level tag into the open echo frame.
#[allow(
    clippy::elidable_lifetime_names,
    reason = "the shared lifetime ties echoed tags to their frame buffers; elision would split them"
)]
fn echo_tag<'a>(cur: &mut EchoFrame<'a>, tag: swf::Tag<'a>) {
    match tag {
        swf::Tag::FrameLabel(fl) => {
            cur.label = Some(String::from_utf8_lossy(fl.label.as_bytes()).into_owned());
            cur.label_is_anchor = fl.is_anchor;
        }
        swf::Tag::ExportAssets(assets) => {
            for a in assets {
                cur.exports.push(FlexExport {
                    id: a.id,
                    name: String::from_utf8_lossy(a.name.as_bytes()).into_owned(),
                });
            }
        }
        swf::Tag::DoAbc2(d) => {
            cur.abcs.push(EchoAbc {
                name: String::from_utf8_lossy(d.name.as_bytes()).into_owned(),
                lazy: d.flags.contains(swf::DoAbc2Flag::LAZY_INITIALIZE),
            });
        }
        swf::Tag::SymbolClass(links) => {
            for l in links {
                let name = String::from_utf8_lossy(l.class_name.as_bytes()).into_owned();
                // Character id 0 is the frame-1 root class, never an asset.
                if l.id == 0 && cur.top.is_none() {
                    cur.top = Some(name);
                } else {
                    cur.symbols.push(FlexSymbol {
                        id: l.id,
                        class_name: name,
                    });
                }
            }
        }
        swf::Tag::ShowFrame => {}
        other => {
            if is_font_tag(&other) {
                cur.fonts.push(other);
            } else if matches!(other, swf::Tag::DoAbc(_)) {
                // Unmerged v1 ABC: no blessed corpus case has one;
                // keep the tag name visible via controls would lie,
                // so record it as a divergence below instead.
                cur.controls.push(other);
            } else {
                // Asset Define* or unexpected control tag: defines
                // keep MovieEncoder order (refs before exports).
                cur.defines.push(other);
            }
        }
    }
}

/// Split a frame-level tag stream at `ShowFrame`.
fn echo_frames(tags: Vec<swf::Tag<'_>>) -> Vec<EchoFrame<'_>> {
    let mut echo_frames: Vec<EchoFrame<'_>> = Vec::new();
    let mut cur = EchoFrame {
        label: None,
        label_is_anchor: false,
        defines: Vec::new(),
        exports: Vec::new(),
        fonts: Vec::new(),
        abcs: Vec::new(),
        symbols: Vec::new(),
        top: None,
        controls: Vec::new(),
    };
    let mut in_frame = false;
    for tag in tags {
        if matches!(tag, swf::Tag::ShowFrame) {
            echo_frames.push(cur);
            cur = EchoFrame {
                label: None,
                label_is_anchor: false,
                defines: Vec::new(),
                exports: Vec::new(),
                fonts: Vec::new(),
                abcs: Vec::new(),
                symbols: Vec::new(),
                top: None,
                controls: Vec::new(),
            };
            in_frame = false;
        } else {
            echo_tag(&mut cur, tag);
            in_frame = true;
        }
    }
    assert!(
        !in_frame,
        "blessed stream must end each frame with ShowFrame"
    );
    echo_frames
}

fn echo_spec<'a>(
    header: &swf::Header,
    tags: Vec<swf::Tag<'a>>,
) -> (FlexMovieSpec<'a>, Vec<String>) {
    let blessed_names: Vec<String> = tags.iter().map(flex_swf::roundtrip::tag_name).collect();
    let (prefix, rest) = echo_prefix(tags);
    let echo_frames = echo_frames(rest);
    let EchoPrefix {
        use_network,
        debug,
        telemetry,
        metadata,
        script_limits,
        background,
        product_build,
    } = prefix;
    let top_level_class = echo_frames.first().and_then(|f| f.top.clone());
    let frames: Vec<FlexFrame<'_>> = echo_frames
        .into_iter()
        .map(|f| {
            let abcs = if f.abcs.is_empty() {
                vec![EchoAbc {
                    name: "frame1".to_string(),
                    lazy: true,
                }]
            } else {
                f.abcs
            };
            // PostLink-merged world: one DoABC2 per frame. The echo
            // keeps the first blessed ABC slot (name + flags); extra
            // slots would diverge on re-emit and are reported.
            let first = &abcs[0];
            FlexFrame {
                label: f.label,
                label_is_anchor: f.label_is_anchor,
                defines: f.defines,
                exports: f.exports,
                fonts: f.fonts,
                abc_name: format!("{}[x{}]", first.name, abcs.len()),
                abc_data: minimal_abc_bytes(),
                extra_abcs: Vec::new(),
                abc_lazy: first.lazy,
                symbols: f.symbols,
                control_tags: f.controls,
            }
        })
        .collect();
    // NOTE: `abc_name` above is a debug marker; fix it to the blessed
    // name before emitting (the `[xN]` suffix only matters if N > 1).
    let spec = FlexMovieSpec {
        config: FlexMovieConfig {
            swf_version: header.version,
            width_px: u32::try_from(header.stage_size.x_max.get() / 20)
                .expect("blessed stage fits u32"),
            height_px: u32::try_from(header.stage_size.y_max.get() / 20)
                .expect("blessed stage fits u32"),
            frame_rate: header.frame_rate.to_f32(),
            background,
            use_network,
            debug,
            advanced_telemetry: telemetry,
            metadata,
            metadata_date: Some("Dec 10, 2026".to_string()),
            metadata_xml: None,
            script_limits,
            product_build,
            product_date: Some(0),
            compress: matches!(header.compression, swf::Compression::Zlib),
            lzma: matches!(header.compression, swf::Compression::Lzma),
        },
        top_level_class,
        frames,
    };
    (spec, blessed_names)
}

/// Compare our re-emission against every compiling blessed case.
///
/// ABC payload bytes are stubbed (blocker 1 owns real codegen), so the
/// comparison is on tag-name sequences only. Panics with per-case first
/// divergences; the counts go into `docs/workflow/spike-linker.md`.
#[test]
fn blessed_tag_sequences_match() {
    let cases_dir: std::path::PathBuf = {
        let mut path = crate::manifest_dir();
        path.push("..");
        path.push("..");
        path.push("tests");
        path.push("blessed");
        path.push("cases");
        path
    };
    let mut case_dirs: Vec<std::path::PathBuf> = std::fs::read_dir(&cases_dir)
        .expect("blessed cases dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    case_dirs.sort();
    let mut total = 0;
    let mut matched = 0;
    let mut failures: Vec<String> = Vec::new();
    for dir in case_dirs {
        let swf_path = dir.join("output.swf");
        if !swf_path.exists() {
            continue; // error cases: nothing to compare.
        }
        total += 1;
        let name = dir
            .file_name()
            .map_or_default(|s| s.to_string_lossy().into_owned());
        let bytes = std::fs::read(&swf_path).expect("read blessed swf");
        let buf = swf::decompress_swf(&bytes[..]).expect("decompress blessed");
        let movie = swf::parse_swf(&buf).expect("parse blessed");
        let (mut spec, blessed_names) = echo_spec(movie.header.swf_header(), movie.tags);
        // Restore plain blessed ABC names (`[xN]` marker is echo-only).
        for f in &mut spec.frames {
            if let Some(pos) = f.abc_name.find("[x") {
                f.abc_name.truncate(pos);
            }
        }
        let ours = emit_movie(spec).expect("emit echo");
        let buf2 = swf::decompress_swf(&ours[..]).expect("decompress ours");
        let movie2 = swf::parse_swf(&buf2).expect("parse ours");
        let our_names: Vec<String> = movie2
            .tags
            .iter()
            .map(flex_swf::roundtrip::tag_name)
            .collect();
        if our_names == blessed_names {
            matched += 1;
        } else {
            let first = our_names
                .iter()
                .zip(blessed_names.iter())
                .position(|(a, b)| a != b)
                .map_or_else(
                    || {
                        format!(
                            "length: ours={} blessed={}",
                            our_names.len(),
                            blessed_names.len()
                        )
                    },
                    |i| {
                        format!(
                            "tag {i}: ours={} blessed={}",
                            our_names.get(i).cloned().unwrap_or_default(),
                            blessed_names.get(i).cloned().unwrap_or_default()
                        )
                    },
                );
            failures.push(format!(
                "{name}: ours=[{}] blessed=[{}] FIRST-DIVERGENCE {first}",
                our_names.join(","),
                blessed_names.join(","),
            ));
        }
    }
    assert!(total > 0, "no compiling blessed cases found");
    assert!(
        failures.is_empty(),
        "{matched}/{total} tag sequences match; failures:\n{}",
        failures.join("\n")
    );
    // Guard the headline count: all compiling cases must match.
    assert_eq!(matched, total);
}
