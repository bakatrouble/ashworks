// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `MorphShapeExportMode.java`
//! (`flash/exporters/modes/MorphShapeExportMode.java`).

use std::fmt;

/// Export mode (Java `MorphShapeExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MorphShapeExportMode {
    /// (Java `SVG`).
    Svg { duration: bool, frames: bool },
    /// (Java `SVG_START_END`).
    SvgStartEnd { duration: bool, frames: bool },
    /// (Java `SVG_FRAMES`).
    SvgFrames { duration: bool, frames: bool },
    /// (Java `CANVAS`).
    Canvas { duration: bool, frames: bool },
    /// (Java `PNG_START_END`).
    PngStartEnd { duration: bool, frames: bool },
    /// (Java `PNG_FRAMES`).
    PngFrames { duration: bool, frames: bool },
    /// (Java `APNG`).
    Apng { duration: bool, frames: bool },
    /// (Java `BMP_START_END`).
    BmpStartEnd { duration: bool, frames: bool },
    /// (Java `BMP_FRAMES`).
    BmpFrames { duration: bool, frames: bool },
    /// (Java `WEBP`).
    Webp { duration: bool, frames: bool },
    /// (Java `WEBP_START_END`).
    WebpStartEnd { duration: bool, frames: bool },
    /// (Java `WEBP_FRAMES`).
    WebpFrames { duration: bool, frames: bool },
    /// (Java `GIF`).
    Gif { duration: bool, frames: bool },
    /// (Java `AVI`).
    Avi { duration: bool, frames: bool },
    /// (Java `SWF`).
    Swf { duration: bool, frames: bool },
}

impl MorphShapeExportMode {
    /// Has duration flag (Java `hasDuration()`).
    #[must_use]
    pub fn has_duration(self) -> bool {
        let (Self::Svg { duration, .. }
        | Self::SvgStartEnd { duration, .. }
        | Self::SvgFrames { duration, .. }
        | Self::Canvas { duration, .. }
        | Self::PngStartEnd { duration, .. }
        | Self::PngFrames { duration, .. }
        | Self::Apng { duration, .. }
        | Self::BmpStartEnd { duration, .. }
        | Self::BmpFrames { duration, .. }
        | Self::Webp { duration, .. }
        | Self::WebpStartEnd { duration, .. }
        | Self::WebpFrames { duration, .. }
        | Self::Gif { duration, .. }
        | Self::Avi { duration, .. }
        | Self::Swf { duration, .. }) = self;
        duration
    }
    /// Has frames flag (Java `hasFrames()`).
    #[must_use]
    pub fn has_frames(self) -> bool {
        let (Self::Svg { frames, .. }
        | Self::SvgStartEnd { frames, .. }
        | Self::SvgFrames { frames, .. }
        | Self::Canvas { frames, .. }
        | Self::PngStartEnd { frames, .. }
        | Self::PngFrames { frames, .. }
        | Self::Apng { frames, .. }
        | Self::BmpStartEnd { frames, .. }
        | Self::BmpFrames { frames, .. }
        | Self::Webp { frames, .. }
        | Self::WebpStartEnd { frames, .. }
        | Self::WebpFrames { frames, .. }
        | Self::Gif { frames, .. }
        | Self::Avi { frames, .. }
        | Self::Swf { frames, .. }) = self;
        frames
    }
}

#[allow(
    clippy::cognitive_complexity,
    reason = "15-variant Java enum name table"
)]
impl fmt::Display for MorphShapeExportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Svg { .. } => "SVG",
            Self::SvgStartEnd { .. } => "SVG_START_END",
            Self::SvgFrames { .. } => "SVG_FRAMES",
            Self::Canvas { .. } => "CANVAS",
            Self::PngStartEnd { .. } => "PNG_START_END",
            Self::PngFrames { .. } => "PNG_FRAMES",
            Self::Apng { .. } => "APNG",
            Self::BmpStartEnd { .. } => "BMP_START_END",
            Self::BmpFrames { .. } => "BMP_FRAMES",
            Self::Webp { .. } => "WEBP",
            Self::WebpStartEnd { .. } => "WEBP_START_END",
            Self::WebpFrames { .. } => "WEBP_FRAMES",
            Self::Gif { .. } => "GIF",
            Self::Avi { .. } => "AVI",
            Self::Swf { .. } => "SWF",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::MorphShapeExportMode;

    #[test]
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "15-variant Java name table assertions"
    )]
    fn java_names_round_trip() {
        assert_eq!(
            MorphShapeExportMode::Svg {
                duration: true,
                frames: false
            }
            .to_string(),
            "SVG"
        );
        assert_eq!(
            MorphShapeExportMode::SvgStartEnd {
                duration: false,
                frames: false
            }
            .to_string(),
            "SVG_START_END"
        );
        assert_eq!(
            MorphShapeExportMode::SvgFrames {
                duration: false,
                frames: true
            }
            .to_string(),
            "SVG_FRAMES"
        );
        assert_eq!(
            MorphShapeExportMode::Canvas {
                duration: true,
                frames: false
            }
            .to_string(),
            "CANVAS"
        );
        assert_eq!(
            MorphShapeExportMode::PngStartEnd {
                duration: false,
                frames: false
            }
            .to_string(),
            "PNG_START_END"
        );
        assert_eq!(
            MorphShapeExportMode::PngFrames {
                duration: false,
                frames: true
            }
            .to_string(),
            "PNG_FRAMES"
        );
        assert_eq!(
            MorphShapeExportMode::Apng {
                duration: true,
                frames: false
            }
            .to_string(),
            "APNG"
        );
        assert_eq!(
            MorphShapeExportMode::BmpStartEnd {
                duration: false,
                frames: false
            }
            .to_string(),
            "BMP_START_END"
        );
        assert_eq!(
            MorphShapeExportMode::BmpFrames {
                duration: false,
                frames: true
            }
            .to_string(),
            "BMP_FRAMES"
        );
        assert_eq!(
            MorphShapeExportMode::Webp {
                duration: true,
                frames: false
            }
            .to_string(),
            "WEBP"
        );
        assert_eq!(
            MorphShapeExportMode::WebpStartEnd {
                duration: false,
                frames: false
            }
            .to_string(),
            "WEBP_START_END"
        );
        assert_eq!(
            MorphShapeExportMode::WebpFrames {
                duration: false,
                frames: true
            }
            .to_string(),
            "WEBP_FRAMES"
        );
        assert_eq!(
            MorphShapeExportMode::Gif {
                duration: true,
                frames: false
            }
            .to_string(),
            "GIF"
        );
        assert_eq!(
            MorphShapeExportMode::Avi {
                duration: true,
                frames: false
            }
            .to_string(),
            "AVI"
        );
        assert_eq!(
            MorphShapeExportMode::Swf {
                duration: true,
                frames: false
            }
            .to_string(),
            "SWF"
        );
    }
}
