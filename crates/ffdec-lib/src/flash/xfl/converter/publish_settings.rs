// SPDX-License-Identifier: LGPL-3.0-or-later
//! PublishSettings model generation (Java
//! `PublishSettings.xml` generation in
//! `XFLConverter.convertSWF`,
//! `XFLConverter.java:6356-6760`): the
//! modeled Format/Html/Flash sections.
//!
//! Deviations (documented): nested
//! `LibraryPath`/`LibraryVersions` entries
//! and the Jpeg/RNWK/Gif/PNG/QT sections are
//! not represented in the flex-xfl publish
//! model and are omitted; the Flash Player
//! version lookup uses the lowest player for
//! the SWF version (Java's HashMap first-wins
//! order is JVM-dependent).

use std::collections::BTreeMap;

use ash_xfl::{
    PublishFlashProps, PublishFormatProps, PublishHtmlProps, PublishProfile, PublishSettings,
};

use crate::flash::swf::Swf;
use crate::flash::swf_compression::SwfCompression;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::xfl::fla_version::FlaVersion;

use super::publish_sections::{format_section, html_section, stream_publish_fields};

pub(super) fn raw_map(entries: &[(&str, String)]) -> BTreeMap<String, String> {
    entries
        .iter()
        .map(|(k, v)| ((*k).to_string(), v.clone()))
        .collect()
}

fn width_height(swf: &Swf) -> (String, String) {
    let w = f64::from(swf.display_rect.x_max - swf.display_rect.x_min) / 20.0;
    let h = f64::from(swf.display_rect.y_max - swf.display_rect.y_min) / 20.0;
    (format!("{w}"), format!("{h}"))
}

/// Flash Player version for a SWF version
/// (Java `FlashPlayerVersion.getFlashPlayerBySwfVersion`).
#[must_use]
pub fn flash_player_for_swf(version: i32) -> String {
    if version > 51 {
        return "51.0".to_string();
    }
    match version {
        10 => "10.0",
        11 => "10.2",
        12 => "10.3",
        13 => "11.0",
        14 => "11.1",
        15 => "11.2",
        16 => "11.3",
        17 => "11.4",
        18 => "11.5",
        19 => "11.6",
        20 => "11.7",
        21 => "11.8",
        22 => "11.9",
        23 => "12.0",
        24 => "13.0",
        25 => "14.0",
        26 => "15.0",
        27 => "16.0",
        28 => "17.0",
        29 => "18.0",
        30 => "19.0",
        31 => "20.0",
        32 => "21.0",
        33 => "22.0",
        34 => "23.0",
        35 => "24.0",
        36 => "25.0",
        37 => "26.0",
        38 => "27.0",
        39 => "28.0",
        40 => "29.0",
        41 => "30.0",
        42 => "31.0",
        43 => "32.0",
        44 => "33.0",
        50 => "50.0",
        51 => "51.0",
        _ => "9.0",
    }
    .to_string()
}

/// Build the publish settings model (Java
/// PublishSettings generation core).
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub fn build_publish_settings(
    swf: &Swf,
    fla_version: FlaVersion,
    base_name: &str,
) -> PublishSettings {
    let (width, height) = width_height(swf);
    let greater_than_cc = fla_version.ordinal() >= FlaVersion::Cc.ordinal();
    let mut protect = false;
    let mut debugging = false;
    let mut script_stuck_delay = 15;
    let mut use_as3 = false;
    let mut use_network = false;
    let mut hardware_acceleration = 0;
    for tag in &swf.tags {
        match tag {
            ResolvedTag::Protect(_) => protect = true,
            ResolvedTag::EnableDebugger(_) | ResolvedTag::EnableDebugger2(_) => debugging = true,
            ResolvedTag::ScriptLimits(sl) => script_stuck_delay = sl.script_timeout_seconds,
            ResolvedTag::FileAttributes(fa) => {
                use_as3 = fa.action_script3;
                use_network = fa.use_network;
                hardware_acceleration = if fa.use_gpu {
                    2
                } else {
                    i32::from(fa.use_direct_blit)
                };
            }
            _ => {}
        }
    }
    let fla_swf_version = swf.version.min(fla_version.max_swf_version());
    let document_class = swf.tags.iter().find_map(|tag| match tag {
        ResolvedTag::SymbolClass(sc) => sc
            .tags
            .iter()
            .zip(&sc.names)
            .find(|(id, _)| **id == 0)
            .map(|(_, name)| name.clone()),
        _ => None,
    });

    let format_raw = format_section(base_name, greater_than_cc);
    let html_raw = html_section(base_name, &width, &height);
    // Stream sound format/compress (Java
    // getFirstNonEmptySoundStreamHead branch).
    let (stream_format, stream_compress) = stream_publish_fields(swf);

    let mut flash_entries: Vec<(&str, String)> = vec![
        ("TopDown", String::new()),
        ("FireFox", String::new()),
        ("Report", "0".to_string()),
        (
            "Protect",
            if protect {
                "1".to_string()
            } else {
                "0".to_string()
            },
        ),
        ("OmitTraceActions", "0".to_string()),
        ("Quality", "80".to_string()),
        ("StreamFormat", stream_format.to_string()),
        ("StreamCompress", stream_compress.to_string()),
        ("EventFormat", "0".to_string()),
        ("EventCompress", "7".to_string()),
        ("OverrideSounds", "0".to_string()),
        ("Version", fla_swf_version.to_string()),
        (
            "ExternalPlayer",
            format!("FlashPlayer{}", flash_player_for_swf(fla_swf_version)),
        ),
        (
            "ActionScriptVersion",
            if use_as3 {
                "3".to_string()
            } else {
                "2".to_string()
            },
        ),
        ("PackageExportFrame", "1".to_string()),
        ("PackagePaths", String::new()),
        ("AS3PackagePaths", ".".to_string()),
        (
            "AS3ConfigConst",
            "CONFIG::FLASH_AUTHORING=\"true\";".to_string(),
        ),
        (
            "DebuggingPermitted",
            if debugging {
                "1".to_string()
            } else {
                "0".to_string()
            },
        ),
        ("DebuggingPassword", String::new()),
        (
            "CompressMovie",
            if matches!(swf.compression, SwfCompression::None) {
                "0".to_string()
            } else {
                "1".to_string()
            },
        ),
        (
            "CompressionType",
            if matches!(
                swf.compression,
                SwfCompression::Lzma | SwfCompression::LzmaAbc
            ) {
                "1".to_string()
            } else {
                "0".to_string()
            },
        ),
        ("InvisibleLayer", "1".to_string()),
        ("DeviceSound", "0".to_string()),
        ("StreamUse8kSampleRate", "0".to_string()),
        ("EventUse8kSampleRate", "0".to_string()),
        (
            "UseNetwork",
            if use_network {
                "1".to_string()
            } else {
                "0".to_string()
            },
        ),
        ("DocumentClass", document_class.unwrap_or_default()),
        ("AS3Strict", "2".to_string()),
        ("AS3Coach", "4".to_string()),
        ("AS3AutoDeclare", "4096".to_string()),
        ("AS3Dialect", "AS3".to_string()),
        ("AS3ExportFrame", "1".to_string()),
        ("AS3Optimize", "1".to_string()),
        ("ExportSwc", "0".to_string()),
        ("ScriptStuckDelay", script_stuck_delay.to_string()),
        ("IncludeXMP", "1".to_string()),
        ("HardwareAcceleration", hardware_acceleration.to_string()),
        ("AS3Flags", "4102".to_string()),
        ("DefaultLibraryLinkage", "rsl".to_string()),
        ("RSLPreloaderMethod", "wrap".to_string()),
        (
            "RSLPreloaderSWF",
            "$(AppConfig)/ActionScript 3.0/rsls/loader_animation.swf".to_string(),
        ),
    ];
    flash_entries.push(("LibraryVersions", String::new()));
    let flash_raw = raw_map(&flash_entries);

    PublishSettings {
        profiles: vec![PublishProfile {
            name: Some("Default".to_string()),
            current: true,
            format: Some(PublishFormatProps {
                flash_enabled: Some(true),
                raw: format_raw,
            }),
            flash: Some(PublishFlashProps {
                quality: Some(80),
                omit_trace_actions: Some(false),
                override_sounds: false,
                compress_movie: Some(!matches!(swf.compression, SwfCompression::None)),
                compression_type: Some(matches!(swf.compression, SwfCompression::Lzma)),
                version: u16::try_from(fla_swf_version).ok(),
                debugging_permitted: Some(debugging),
                document_class: None,
                as3_strict: Some(true),
                as3_optimize: Some(true),
                package_paths: None,
                as3_package_paths: Some(".".to_string()),
                raw: flash_raw,
            }),
            html: Some(PublishHtmlProps { raw: html_raw }),
            raw_attrs: BTreeMap::new(),
        }],
    }
}
