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

use crate::xfl::fla_version::FlaVersion;
use ffdec_swf::swf::Swf;
use ffdec_swf::swf_compression::SwfCompression;
use ffdec_swf::tags::resolved_tag::ResolvedTag;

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

const FLAG_PROTECT: u8 = 1;
const FLAG_DEBUGGING: u8 = 2;
const FLAG_USE_AS3: u8 = 4;
const FLAG_USE_NETWORK: u8 = 8;

/// Tag-scan flags of a publish target.
struct PublishFlags {
    bits: u8,
    script_stuck_delay: i32,
    hardware_acceleration: i32,
}

impl PublishFlags {
    fn protect(&self) -> bool {
        self.bits & FLAG_PROTECT != 0
    }

    fn debugging(&self) -> bool {
        self.bits & FLAG_DEBUGGING != 0
    }

    fn use_as3(&self) -> bool {
        self.bits & FLAG_USE_AS3 != 0
    }

    fn use_network(&self) -> bool {
        self.bits & FLAG_USE_NETWORK != 0
    }
}

/// Scans tags for the publish flags.
fn publish_flags(swf: &Swf) -> PublishFlags {
    let mut flags = PublishFlags {
        bits: 0,
        script_stuck_delay: 15,
        hardware_acceleration: 0,
    };
    for tag in &swf.tags {
        match tag {
            ResolvedTag::Protect(_) => flags.bits |= FLAG_PROTECT,
            ResolvedTag::EnableDebugger(_) | ResolvedTag::EnableDebugger2(_) => {
                flags.bits |= FLAG_DEBUGGING;
            }
            ResolvedTag::ScriptLimits(sl) => flags.script_stuck_delay = sl.script_timeout_seconds,
            ResolvedTag::FileAttributes(fa) => {
                if fa.action_script3 {
                    flags.bits |= FLAG_USE_AS3;
                } else {
                    flags.bits &= !FLAG_USE_AS3;
                }
                if fa.use_network {
                    flags.bits |= FLAG_USE_NETWORK;
                } else {
                    flags.bits &= !FLAG_USE_NETWORK;
                }
                flags.hardware_acceleration = if fa.use_gpu {
                    2
                } else {
                    i32::from(fa.use_direct_blit)
                };
            }
            _ => {}
        }
    }
    flags
}

/// Document class name from the symbol class tags.
fn document_class_of(swf: &Swf) -> Option<String> {
    swf.tags.iter().find_map(|tag| match tag {
        ResolvedTag::SymbolClass(sc) => sc
            .tags
            .iter()
            .zip(&sc.names)
            .find(|(id, _)| **id == 0)
            .map(|(_, name)| name.clone()),
        _ => None,
    })
}

/// `"1"`/`"0"` flag entry value.
fn flag01(on: bool) -> String {
    u8::from(on).to_string()
}

/// Flash-section raw entries of the publish settings.
fn flash_entries(
    swf: &Swf,
    flags: &PublishFlags,
    fla_swf_version: i32,
    document_class: Option<String>,
    stream_format: i32,
    stream_compress: i32,
) -> Vec<(&'static str, String)> {
    let mut entries: Vec<(&str, String)> = vec![
        ("TopDown", String::new()),
        ("FireFox", String::new()),
        ("Report", "0".to_string()),
        ("Protect", flag01(flags.protect())),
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
            (if flags.use_as3() { 3 } else { 2 }).to_string(),
        ),
        ("PackageExportFrame", "1".to_string()),
        ("PackagePaths", String::new()),
        ("AS3PackagePaths", ".".to_string()),
        (
            "AS3ConfigConst",
            "CONFIG::FLASH_AUTHORING=\"true\";".to_string(),
        ),
        ("DebuggingPermitted", flag01(flags.debugging())),
        ("DebuggingPassword", String::new()),
        (
            "CompressMovie",
            flag01(!matches!(swf.compression, SwfCompression::None)),
        ),
        (
            "CompressionType",
            flag01(matches!(
                swf.compression,
                SwfCompression::Lzma | SwfCompression::LzmaAbc
            )),
        ),
        ("InvisibleLayer", "1".to_string()),
        ("DeviceSound", "0".to_string()),
        ("StreamUse8kSampleRate", "0".to_string()),
        ("EventUse8kSampleRate", "0".to_string()),
        ("UseNetwork", flag01(flags.use_network())),
        ("DocumentClass", document_class.unwrap_or_default()),
        ("IncludeAllScripts", "1".to_string()),
        ("AS3Strict", "2".to_string()),
        ("AS3Coach", "4".to_string()),
        ("AS3AutoDeclare", "4096".to_string()),
        ("AS3Dialect", "AS3".to_string()),
        ("AS3ExportFrame", "1".to_string()),
        ("AS3Optimize", "1".to_string()),
        ("ExportSwc", "0".to_string()),
        ("ScriptStuckDelay", flags.script_stuck_delay.to_string()),
        ("IncludeXMP", "1".to_string()),
        (
            "HardwareAcceleration",
            flags.hardware_acceleration.to_string(),
        ),
        ("AS3Flags", "4102".to_string()),
        ("DefaultLibraryLinkage", "rsl".to_string()),
        ("RSLPreloaderMethod", "wrap".to_string()),
        (
            "RSLPreloaderSWF",
            "$(AppConfig)/ActionScript 3.0/rsls/loader_animation.swf".to_string(),
        ),
    ];
    entries.push(("LibraryVersions", String::new()));
    entries
}

/// Build the publish settings model (Java
/// PublishSettings generation core).
#[must_use]
pub fn build_publish_settings(
    swf: &Swf,
    fla_version: FlaVersion,
    base_name: &str,
) -> PublishSettings {
    let (width, height) = width_height(swf);
    let greater_than_cc = fla_version.ordinal() >= FlaVersion::Cc.ordinal();
    let flags = publish_flags(swf);
    let fla_swf_version = swf.version.min(fla_version.max_swf_version());
    let format_raw = format_section(base_name, greater_than_cc);
    let html_raw = html_section(base_name, &width, &height);
    // Stream sound format/compress (Java
    // getFirstNonEmptySoundStreamHead branch).
    let (stream_format, stream_compress) = stream_publish_fields(swf);
    let flash_raw = raw_map(&flash_entries(
        swf,
        &flags,
        fla_swf_version,
        document_class_of(swf),
        stream_format,
        stream_compress,
    ));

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
                debugging_permitted: Some(flags.debugging()),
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
