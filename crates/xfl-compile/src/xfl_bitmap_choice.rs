// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-item bitmap encoding choice: `MediaItem` attrs
//! -> jpeg/imported-JPEG/lossless + quality, registered
//! by item name and href for the bitmap lowerer.

use ash_xfl::{MediaItem, MediaKind};
use std::collections::HashMap;

/// Per-item bitmap encoding choice from `MediaItem` attrs:
/// jpeg iff the type says jpeg/jpg, else lossless; quality
/// rounded+clamped 0..=100 with the supplied default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BitmapChoice {
    pub jpeg: bool,
    pub quality: u8,
    /// Imported-JPEG item (`isJPEG="true"`): bytes
    /// are already JPEG, publish verbatim.
    pub imported_jpeg: bool,
    /// Library smoothing (`DOMBitmapItem allowSmoothing`,
    /// FFDec `XFLConverter.java:2553-2555`): absent or
    /// not `"true"` publishes non-smoothed bitmap fills.
    pub allow_smoothing: bool,
}

impl BitmapChoice {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "quality rounded and clamped to 0..=100 before cast"
    )]
    fn from_media(item: &MediaItem, default_quality: u8) -> Self {
        // JPEG items carry `isJPEG="true"` rather than a
        // compressionType (Flash/FFDec convention,
        // XFLConverter.java:2566).
        let imported_jpeg = item.raw_attrs.get("isJPEG").is_some_and(|v| v == "true");
        let jpeg = imported_jpeg
            || item
                .compression_type
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case("jpeg") || t.eq_ignore_ascii_case("jpg"));
        let quality = item.quality.map_or(default_quality, |q| {
            // `as u8` saturates on overflow and maps NaN to 0;
            // clamp first for the normal range.
            q.round().clamp(0.0, 100.0) as u8
        });
        let allow_smoothing = item
            .raw_attrs
            .get("allowSmoothing")
            .is_some_and(|v| v == "true");
        Self {
            jpeg,
            quality,
            imported_jpeg,
            allow_smoothing,
        }
    }

    pub(crate) fn register(
        map: &mut HashMap<String, BitmapChoice>,
        hrefs: &mut HashMap<String, String>,
        item: &MediaItem,
        overwrite: bool,
        default_quality: u8,
    ) {
        if item.kind != MediaKind::Bitmap {
            return;
        }
        let choice = Self::from_media(item, default_quality);
        for key in [item.name.as_deref(), item.href.as_deref()]
            .into_iter()
            .flatten()
        {
            if overwrite {
                map.insert(key.to_string(), choice);
            } else {
                map.entry(key.to_string()).or_insert(choice);
            }
        }
        // Name-form references resolve their file through href.
        if let (Some(name), Some(href)) = (item.name.as_deref(), item.href.as_deref()) {
            if overwrite {
                hrefs.insert(name.to_string(), href.to_string());
            } else {
                hrefs
                    .entry(name.to_string())
                    .or_insert_with(|| href.to_string());
            }
        }
    }
}
