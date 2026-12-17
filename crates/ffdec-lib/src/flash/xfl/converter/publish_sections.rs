// SPDX-License-Identifier: LGPL-3.0-or-later
//! PublishSettings Format/Html section
//! generation (Java `PublishSettings.xml`
//! generation, `XFLConverter.java:6356-6760`).

use std::collections::BTreeMap;

use crate::flash::swf::Swf;

use super::media::{first_mp3_frame_bitrate_pub, stream_sound_fields};
use super::publish_settings::raw_map;

pub(super) fn format_section(base_name: &str, greater_than_cc: bool) -> BTreeMap<String, String> {
    raw_map(&[
        ("defaultNames", "1".to_string()),
        ("flash", "1".to_string()),
        ("projectorWin", "0".to_string()),
        ("projectorMac", "0".to_string()),
        ("html", "1".to_string()),
        ("gif", "0".to_string()),
        ("jpeg", "0".to_string()),
        ("png", "0".to_string()),
        (if greater_than_cc { "svg" } else { "qt" }, "0".to_string()),
        ("rnwk", "0".to_string()),
        ("swc", "0".to_string()),
        ("flashDefaultName", "1".to_string()),
        ("projectorWinDefaultName", "1".to_string()),
        ("projectorMacDefaultName", "1".to_string()),
        ("htmlDefaultName", "1".to_string()),
        ("gifDefaultName", "1".to_string()),
        ("jpegDefaultName", "1".to_string()),
        ("pngDefaultName", "1".to_string()),
        (
            if greater_than_cc {
                "svgDefaultName"
            } else {
                "qtDefaultName"
            },
            "1".to_string(),
        ),
        ("swcDefaultName", "1".to_string()),
        ("flashFileName", format!("{base_name}.swf")),
        ("projectorWinFileName", format!("{base_name}.exe")),
        ("projectorMacFileName", format!("{base_name}.app")),
        ("htmlFileName", format!("{base_name}.html")),
        ("gifFileName", format!("{base_name}.gif")),
        ("jpegFileName", format!("{base_name}.jpg")),
        ("pngFileName", format!("{base_name}.png")),
        (
            if greater_than_cc {
                "svgFileName"
            } else {
                "qtFileName"
            },
            "1".to_string(),
        ),
        ("rnwkFileName", format!("{base_name}.smil")),
        ("swcFileName", format!("{base_name}.swc")),
    ])
}

pub(super) fn html_section(base_name: &str, width: &str, height: &str) -> BTreeMap<String, String> {
    raw_map(&[
    ("VersionDetectionIfAvailable", "0".to_string()),
    ("VersionInfo", "12,0,0,0;11,2,0,0;11,1,0,0;10,3,0,0;10,2,153,0;10,1,52,0;9,0,124,0;8,0,24,0;7,0,14,0;6,0,79,0;5,0,58,0;4,0,32,0;3,0,8,0;2,0,1,12;1,0,0,1;".to_string()),
    ("UsingDefaultContentFilename", "1".to_string()),
    ("ContentFilename", format!("{base_name}_content.html")),
    ("AlternateFilename", format!("{base_name}_alternate.html")),
    ("UsingOwnAlternateFile", "0".to_string()),
    ("OwnAlternateFilename", String::new()),
    ("Width", width.to_string()),
    ("Height", height.to_string()),
    ("Align", "0".to_string()),
    ("Units", "0".to_string()),
    ("Loop", "1".to_string()),
    ("StartPaused", "0".to_string()),
    ("Scale", "0".to_string()),
    ("HorizontalAlignment", "1".to_string()),
    ("VerticalAlignment", "1".to_string()),
    ("Quality", "4".to_string()),
    ("DeblockingFilter", "0".to_string()),
    ("WindowMode", "0".to_string()),
    ("DisplayMenu", "1".to_string()),
    ("DeviceFont", "0".to_string()),
    ("TemplateFileName", String::new()),
    ("showTagWarnMsg", "1".to_string()),
    ])
}

pub(super) fn stream_publish_fields(swf: &Swf) -> (i32, i32) {
    // Java: no stream head -> (0, 7).
    let Some((format, rate, stereo, data)) = stream_sound_fields(&swf.tags) else {
        return (0, 7);
    };
    let mut stream_format = 0_i32;
    let mut stream_compress = 0_i32;
    if matches!(format, 1 | 3 | 0) {
        if stereo {
            stream_format += 1;
        }
        stream_format += match rate {
            0 => 0,
            1 => 2,
            2 => 4,
            _ => 6,
        };
        if format == 1 && !data.is_empty() {
            stream_compress = 2 + i32::from(data[0] >> 6);
        }
    }
    if format == 11 {
        stream_compress = 18;
    }
    if format == 2 {
        stream_format = -1;
        if !stereo {
            stream_format += 1;
        }
        stream_format += 4;
        if data.is_empty() {
            stream_compress = 17;
        } else if let Some(bitrate) = first_mp3_frame_bitrate_pub(&data) {
            stream_compress = match bitrate {
                8 => 6,
                16 => 7,
                20 => 8,
                24 => 9,
                32 => 10,
                40 => 11,
                48 => 12,
                56 => 13,
                64 => 14,
                80 => 15,
                112 => 16,
                _ => 17,
            };
        }
    }
    (stream_format, stream_compress)
}
