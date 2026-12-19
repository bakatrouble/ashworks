// SPDX-License-Identifier: LGPL-3.0-or-later
//! Exporter mode enum tests (FLEX-157 lane=exporters;
//! relocated from inline `#[cfg(test)]` modules per the
//! layout gate — assertions unchanged).

mod binary_data_export_mode_tests {
    use ffdec_lib::flash::exporters::modes::binary_data_export_mode::BinaryDataExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(BinaryDataExportMode::Raw.to_string(), "RAW");
    }
}

mod button_export_mode_tests {
    use ffdec_lib::flash::exporters::modes::button_export_mode::ButtonExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(ButtonExportMode::Png.to_string(), "PNG");
        assert_eq!(ButtonExportMode::Svg.to_string(), "SVG");
        assert_eq!(ButtonExportMode::SvgCombined.to_string(), "SVG_COMBINED");
        assert_eq!(ButtonExportMode::Bmp.to_string(), "BMP");
        assert_eq!(ButtonExportMode::Webp.to_string(), "WEBP");
        assert_eq!(ButtonExportMode::Swf.to_string(), "SWF");
    }
}

mod exe_export_mode_tests {
    use ffdec_lib::flash::exporters::modes::exe_export_mode::ExeExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(ExeExportMode::Wrapper.to_string(), "WRAPPER");
        assert_eq!(ExeExportMode::ProjectorWin.to_string(), "PROJECTOR_WIN");
        assert_eq!(ExeExportMode::ProjectorMac.to_string(), "PROJECTOR_MAC");
        assert_eq!(ExeExportMode::ProjectorLinux.to_string(), "PROJECTOR_LINUX");
    }
}

mod font4_export_mode_tests {
    use ffdec_lib::flash::exporters::modes::font4_export_mode::Font4ExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(Font4ExportMode::Cff.to_string(), "CFF");
    }
}

mod font_export_mode_tests {
    use ffdec_lib::flash::exporters::modes::font_export_mode::FontExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(FontExportMode::Ttf.to_string(), "TTF");
        assert_eq!(FontExportMode::Woff.to_string(), "WOFF");
    }
}

mod frame_export_mode_tests {
    use ffdec_lib::flash::exporters::modes::frame_export_mode::FrameExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(FrameExportMode::Png.to_string(), "PNG");
        assert_eq!(FrameExportMode::Apng.to_string(), "APNG");
        assert_eq!(FrameExportMode::Gif.to_string(), "GIF");
        assert_eq!(FrameExportMode::Avi.to_string(), "AVI");
        assert_eq!(FrameExportMode::Svg.to_string(), "SVG");
        assert_eq!(FrameExportMode::Canvas.to_string(), "CANVAS");
        assert_eq!(FrameExportMode::Pdf.to_string(), "PDF");
        assert_eq!(FrameExportMode::Bmp.to_string(), "BMP");
        assert_eq!(FrameExportMode::Webp.to_string(), "WEBP");
        assert_eq!(FrameExportMode::WebpAnimated.to_string(), "WEBP_ANIMATED");
        assert_eq!(FrameExportMode::As3.to_string(), "AS3");
        assert_eq!(FrameExportMode::Swf.to_string(), "SWF");
    }
}

mod image_export_mode_tests {
    use ffdec_lib::flash::exporters::modes::image_export_mode::ImageExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(ImageExportMode::PngGifJpeg.to_string(), "PNG_GIF_JPEG");
        assert_eq!(ImageExportMode::Png.to_string(), "PNG");
        assert_eq!(ImageExportMode::Jpeg.to_string(), "JPEG");
        assert_eq!(ImageExportMode::Bmp.to_string(), "BMP");
        assert_eq!(
            ImageExportMode::PngGifJpegAlpha.to_string(),
            "PNG_GIF_JPEG_ALPHA"
        );
        assert_eq!(ImageExportMode::Webp.to_string(), "WEBP");
    }
}

mod morph_shape_export_mode_tests {
    use ffdec_lib::flash::exporters::modes::morph_shape_export_mode::MorphShapeExportMode;

    #[test]
    #[expect(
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

mod movie_export_mode_tests {
    use ffdec_lib::flash::exporters::modes::movie_export_mode::MovieExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(MovieExportMode::Flv.to_string(), "FLV");
    }
}

mod script_export_mode_tests {
    use ffdec_lib::flash::exporters::modes::script_export_mode::ScriptExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(ScriptExportMode::As.to_string(), "AS");
        assert_eq!(ScriptExportMode::Pcode.to_string(), "PCODE");
        assert_eq!(ScriptExportMode::PcodeHex.to_string(), "PCODE_HEX");
        assert_eq!(
            ScriptExportMode::PcodeGraphviz.to_string(),
            "PCODE_GRAPHVIZ"
        );
        assert_eq!(ScriptExportMode::Hex.to_string(), "HEX");
        assert_eq!(ScriptExportMode::Constants.to_string(), "CONSTANTS");
        assert_eq!(
            ScriptExportMode::AsMethodStubs.to_string(),
            "AS_METHOD_STUBS"
        );
    }
}

mod shape_export_mode_tests {
    use ffdec_lib::flash::exporters::modes::shape_export_mode::ShapeExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(ShapeExportMode::Svg.to_string(), "SVG");
        assert_eq!(ShapeExportMode::Png.to_string(), "PNG");
        assert_eq!(ShapeExportMode::Canvas.to_string(), "CANVAS");
        assert_eq!(ShapeExportMode::Bmp.to_string(), "BMP");
        assert_eq!(ShapeExportMode::Webp.to_string(), "WEBP");
        assert_eq!(ShapeExportMode::As3.to_string(), "AS3");
        assert_eq!(ShapeExportMode::Swf.to_string(), "SWF");
    }
}

mod sound_export_mode_tests {
    use ffdec_lib::flash::exporters::modes::sound_export_mode::SoundExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(SoundExportMode::Mp3WavFlv.to_string(), "MP3_WAV_FLV");
        assert_eq!(SoundExportMode::Flv.to_string(), "FLV");
        assert_eq!(SoundExportMode::Mp3Wav.to_string(), "MP3_WAV");
        assert_eq!(SoundExportMode::Wav.to_string(), "WAV");
    }
}

mod sprite_export_mode_tests {
    use ffdec_lib::flash::exporters::modes::sprite_export_mode::SpriteExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(SpriteExportMode::Png.to_string(), "PNG");
        assert_eq!(SpriteExportMode::Apng.to_string(), "APNG");
        assert_eq!(SpriteExportMode::Gif.to_string(), "GIF");
        assert_eq!(SpriteExportMode::Avi.to_string(), "AVI");
        assert_eq!(SpriteExportMode::Svg.to_string(), "SVG");
        assert_eq!(SpriteExportMode::Canvas.to_string(), "CANVAS");
        assert_eq!(SpriteExportMode::Pdf.to_string(), "PDF");
        assert_eq!(SpriteExportMode::Bmp.to_string(), "BMP");
        assert_eq!(SpriteExportMode::Webp.to_string(), "WEBP");
        assert_eq!(SpriteExportMode::WebpAnimated.to_string(), "WEBP_ANIMATED");
        assert_eq!(SpriteExportMode::As3.to_string(), "AS3");
        assert_eq!(SpriteExportMode::Swf.to_string(), "SWF");
    }
}

mod symbol_class_export_mode_tests {
    use ffdec_lib::flash::exporters::modes::symbol_class_export_mode::SymbolClassExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(SymbolClassExportMode::Csv.to_string(), "CSV");
    }
}

mod text_export_mode_tests {
    use ffdec_lib::flash::exporters::modes::text_export_mode::TextExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(TextExportMode::Plain.to_string(), "PLAIN");
        assert_eq!(TextExportMode::Formatted.to_string(), "FORMATTED");
        assert_eq!(TextExportMode::Svg.to_string(), "SVG");
    }
}
