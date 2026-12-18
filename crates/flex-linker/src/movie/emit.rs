//! `movie::emit`: split from `movie.rs`.
#![allow(
    clippy::cast_possible_truncation,
    reason = "SWF frame counts are u16 by encoding; movies never approach the bound"
)]
use super::{
    FLEX_MAJOR_VERSION, FLEX_MINOR_VERSION, FLEX_PRODUCT_EDITION, FLEX_PRODUCT_ID, FlexFrame,
    FlexMovieConfig, FlexMovieSpec, NO_PASSWORD, current_metadata_date, current_product_date,
    debug_id, metadata_xml,
};

/// Owned per-frame buffers hoisted above the tag vec so borrows live
/// until `write_swf` finishes.
struct OwnedFrame {
    label: Option<String>,
    export_names: Vec<String>,
    symbol_names: Vec<String>,
    abc_name: String,
    abc_data: Vec<u8>,
    extra_abcs: Vec<(String, Vec<u8>)>,
    top: Option<String>,
}

/// Movie-level prefix tags in `MovieEncoder.export` order: file
/// attributes, telemetry, metadata, debugger, script limits, background,
/// product info.
fn push_movie_prefix<'t>(
    tags: &mut Vec<swf::Tag<'t>>,
    config: &FlexMovieConfig,
    metadata_ref: Option<&'t swf::SwfStr>,
) {
    if config.swf_version >= 8 {
        let mut file_attrs = swf::FileAttributes::empty();
        if config.swf_version >= 9 {
            file_attrs |= swf::FileAttributes::IS_ACTION_SCRIPT_3;
        }
        if config.use_network {
            file_attrs |= swf::FileAttributes::USE_NETWORK_SANDBOX;
        }
        if metadata_ref.is_some() {
            // `MovieEncoder`: `fileAttributes.hasMetadata = true`.
            file_attrs |= swf::FileAttributes::HAS_METADATA;
        }
        tags.push(swf::Tag::FileAttributes(file_attrs));
    }
    if config.advanced_telemetry {
        // Java writes 2 reserved bytes when enabled (Ruffle: empty hash).
        tags.push(swf::Tag::EnableTelemetry { password_hash: &[] });
    }
    if let Some(xml) = metadata_ref {
        tags.push(swf::Tag::Metadata(xml));
    }
    if config.debug {
        // Java `TagEncoder`: `EnableDebugger2` + a random `DebugId` uuid.
        tags.push(swf::Tag::EnableDebugger2(swf::SwfStr::from_utf8_str(
            NO_PASSWORD,
        )));
        tags.push(swf::Tag::DebugId(debug_id()));
    }
    if let Some((recursion, timeout)) = config.script_limits {
        tags.push(swf::Tag::ScriptLimits {
            max_recursion_depth: recursion,
            timeout_in_seconds: timeout,
        });
    }
    let (br, bg, bb) = config.background;
    tags.push(swf::Tag::SetBackgroundColor(swf::Color {
        r: br,
        g: bg,
        b: bb,
        a: 255,
    }));
    tags.push(swf::Tag::ProductInfo(swf::ProductInfo {
        product_id: FLEX_PRODUCT_ID,
        edition: FLEX_PRODUCT_EDITION,
        major_version: FLEX_MAJOR_VERSION,
        minor_version: FLEX_MINOR_VERSION,
        build_number: config.product_build,
        compilation_date: config.product_date.unwrap_or_else(current_product_date),
    }));
}

/// One frame's tags: label, defines, fonts, exports, the `DoABC2`,
/// `SymbolClass` (assets then `topLevelClass` on frame 1), controls.
///
/// Fonts precede `ExportAssets`: Java defines every symbol-bound font
/// in the references phase (`Frame.getReferences` walks
/// `symbolClass.class2tag` values before `MovieEncoder` writes the
/// exports tag), and the later fonts walk skips tags already done.
fn push_frame_tags<'t>(tags: &mut Vec<swf::Tag<'t>>, frame: FlexFrame<'t>, own: &'t OwnedFrame) {
    if let Some(label) = &own.label {
        tags.push(swf::Tag::FrameLabel(swf::FrameLabel {
            label: swf::SwfStr::from_utf8_str(label),
            is_anchor: frame.label_is_anchor,
        }));
    }
    // Character definitions emit in the references phase
    // (before ABCs, `MovieEncoder.java:132-140`); control
    // tags staged in defines (XFL document timelines place
    // objects and advance frames from the same vec) defer to
    // the control position after SymbolClass, as Java emits
    // `frame.controlTags` there (`MovieEncoder.java:204-208`)
    // — otherwise the timeline's first ShowFrame would end
    // frame 1 before its ABC/SymbolClass execute.
    let mut deferred_control: Vec<swf::Tag<'_>> = Vec::new();
    for tag in frame.defines {
        if matches!(
            tag,
            swf::Tag::PlaceObject(_) | swf::Tag::RemoveObject(_) | swf::Tag::ShowFrame
        ) {
            deferred_control.push(tag);
        } else {
            tags.push(tag);
        }
    }
    for tag in frame.fonts {
        tags.push(tag);
    }
    if !frame.exports.is_empty() {
        let assets: Vec<swf::ExportedAsset<'_>> = frame
            .exports
            .iter()
            .zip(own.export_names.iter())
            .map(|(e, name)| swf::ExportedAsset {
                id: e.id,
                name: swf::SwfStr::from_utf8_str(name),
            })
            .collect();
        tags.push(swf::Tag::ExportAssets(assets));
    }
    // Frames with no new exports carry no `DoABC` (the reference's empty
    // `-frames.frame` shells); every other frame merges exactly one.
    if !own.abc_data.is_empty() {
        let flags = if frame.abc_lazy {
            swf::DoAbc2Flag::LAZY_INITIALIZE
        } else {
            swf::DoAbc2Flag::empty()
        };
        tags.push(swf::Tag::DoAbc2(swf::DoAbc2 {
            flags,
            name: swf::SwfStr::from_utf8_str(&own.abc_name),
            data: own.abc_data.as_slice(),
        }));
        // Debug compiles export every script unmerged, each under its
        // own name, right after the frame's first `DoABC2`.
        for (name, data) in &own.extra_abcs {
            tags.push(swf::Tag::DoAbc2(swf::DoAbc2 {
                flags,
                name: swf::SwfStr::from_utf8_str(name),
                data: data.as_slice(),
            }));
        }
    }
    if !frame.symbols.is_empty() || own.top.is_some() {
        // Emission follows the order the callers staged
        // (`symbol_class_order`, input order).
        let emit_order = crate::link::symbol_class_emit_walk(&own.symbol_names);
        let mut links: Vec<swf::SymbolClassLink<'_>> = emit_order
            .iter()
            .map(|&slot| swf::SymbolClassLink {
                id: frame.symbols[slot].id,
                class_name: swf::SwfStr::from_utf8_str(&own.symbol_names[slot]),
            })
            .collect();
        // `MovieEncoder`: `topLevelClass` lands on frame 1, after the
        // frame's own bindings.
        if let Some(top) = &own.top {
            links.push(swf::SymbolClassLink {
                id: 0,
                class_name: swf::SwfStr::from_utf8_str(top),
            });
        }
        tags.push(swf::Tag::SymbolClass(links));
    }
    tags.extend(deferred_control);
    for tag in frame.control_tags {
        tags.push(tag);
    }
    tags.push(swf::Tag::ShowFrame);
}

/// Assemble + write the SWF, following `MovieEncoder.export` order.
///
/// Consumes the spec so owned per-frame buffers (`abc_data`, label/export/
/// symbol names) can back the borrowed `SwfStr`s for the duration of the
/// write. Returns zlib-compressed (`CWS`) bytes by default.
pub fn emit_movie(spec: FlexMovieSpec<'_>) -> Result<Vec<u8>, swf::error::Error> {
    let FlexMovieSpec {
        config,
        top_level_class,
        mut frames,
    } = spec;

    // Hoist every owned string/buffer above the tag vec so borrows live
    // until `write_swf` finishes.
    let metadata_owned: Option<String> = if config.metadata {
        Some(if let Some(xml) = config.metadata_xml.clone() {
            xml
        } else {
            let date = config
                .metadata_date
                .clone()
                .unwrap_or_else(current_metadata_date);
            metadata_xml(&date)
        })
    } else {
        None
    };
    let metadata_ref: Option<&swf::SwfStr> =
        metadata_owned.as_deref().map(swf::SwfStr::from_utf8_str);
    let mut owned: Vec<OwnedFrame> = Vec::with_capacity(frames.len());
    for (i, f) in frames.iter_mut().enumerate() {
        owned.push(OwnedFrame {
            label: f.label.take(),
            export_names: f.exports.iter().map(|e| e.name.clone()).collect(),
            symbol_names: f.symbols.iter().map(|s| s.class_name.clone()).collect(),
            abc_name: std::mem::take(&mut f.abc_name),
            abc_data: std::mem::take(&mut f.abc_data),
            extra_abcs: std::mem::take(&mut f.extra_abcs),
            top: if i == 0 {
                top_level_class.clone()
            } else {
                None
            },
        });
    }

    let header = swf::Header {
        compression: if !config.compress {
            swf::Compression::None
        } else if config.lzma {
            swf::Compression::Lzma
        } else {
            swf::Compression::Zlib
        },
        version: config.swf_version,
        stage_size: swf::Rectangle {
            x_min: swf::Twips::ZERO,
            x_max: swf::Twips::from_pixels(f64::from(config.width_px)),
            y_min: swf::Twips::ZERO,
            y_max: swf::Twips::from_pixels(f64::from(config.height_px)),
        },
        frame_rate: swf::Fixed8::from_f32(config.frame_rate),
        // Bootstrap frames each emit one ShowFrame; XFL
        // defs_tags staged into a frame's defines carry the
        // document timeline's own ShowFrames, which also
        // advance the playhead — count every emitted frame.
        num_frames: u16::try_from(
            frames.len()
                + frames
                    .iter()
                    .map(|f| {
                        f.defines
                            .iter()
                            .filter(|t| matches!(t, swf::Tag::ShowFrame))
                            .count()
                    })
                    .sum::<usize>(),
        )
        .unwrap_or(u16::MAX),
    };

    let mut tags: Vec<swf::Tag<'_>> = Vec::new();
    push_movie_prefix(&mut tags, &config, metadata_ref);

    for (frame, own) in frames.into_iter().zip(owned.iter()) {
        push_frame_tags(&mut tags, frame, own);
    }

    let mut buf = Vec::new();
    flex_swf::write::write_swf_java(&header, &tags, &mut buf)?;
    Ok(buf)
}
