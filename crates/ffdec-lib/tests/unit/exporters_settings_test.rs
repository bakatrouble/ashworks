// SPDX-License-Identifier: LGPL-3.0-or-later
//! Exporter settings tests (FLEX-157 lane=exporters;
//! relocated from inline `#[cfg(test)]` modules per the
//! layout gate — assertions unchanged).

mod binary_data_export_settings_tests {
    use ffdec_lib::flash::exporters::settings::binary_data_export_settings::BinaryDataExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(BinaryDataExportSettings::EXPORT_FOLDER_NAME, "binaryData");
    }
}

mod button_export_settings_tests {
    use ffdec_lib::flash::exporters::settings::button_export_settings::ButtonExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(ButtonExportSettings::EXPORT_FOLDER_NAME, "buttons");
    }
}

mod font4_export_settings_tests {
    use ffdec_lib::flash::exporters::settings::font4_export_settings::Font4ExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(Font4ExportSettings::EXPORT_FOLDER_NAME, "fonts");
    }
}

mod font_export_settings_tests {
    use ffdec_lib::flash::exporters::settings::font_export_settings::FontExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(FontExportSettings::EXPORT_FOLDER_NAME, "fonts");
    }
}

mod frame_export_settings_tests {
    use ffdec_lib::flash::exporters::settings::frame_export_settings::FrameExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(FrameExportSettings::EXPORT_FOLDER_NAME, "frames");
    }
}

mod image_export_settings_tests {
    use ffdec_lib::flash::exporters::settings::image_export_settings::ImageExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(ImageExportSettings::EXPORT_FOLDER_NAME, "images");
    }
}

mod morph_shape_export_settings_tests {
    use ffdec_lib::flash::exporters::settings::morph_shape_export_settings::MorphShapeExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(MorphShapeExportSettings::EXPORT_FOLDER_NAME, "morphshapes");
    }
}

mod movie_export_settings_tests {
    use ffdec_lib::flash::exporters::settings::movie_export_settings::MovieExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(MovieExportSettings::EXPORT_FOLDER_NAME, "movies");
    }
}

mod script_export_settings_tests {
    use ffdec_lib::flash::exporters::settings::script_export_settings::ScriptExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(ScriptExportSettings::EXPORT_FOLDER_NAME, "scripts");
    }
}

mod shape_export_settings_tests {
    use ffdec_lib::flash::exporters::settings::shape_export_settings::ShapeExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(ShapeExportSettings::EXPORT_FOLDER_NAME, "shapes");
    }
}

mod sound_export_settings_tests {
    use ffdec_lib::flash::exporters::settings::sound_export_settings::SoundExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(SoundExportSettings::EXPORT_FOLDER_NAME, "sounds");
    }
}

mod sprite_export_settings_tests {
    use ffdec_lib::flash::exporters::settings::sprite_export_settings::SpriteExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(SpriteExportSettings::EXPORT_FOLDER_NAME, "sprites");
    }
}

mod symbol_class_export_settings_tests {
    use ffdec_lib::flash::exporters::settings::symbol_class_export_settings::SymbolClassExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(SymbolClassExportSettings::EXPORT_FOLDER_NAME, "symbolClass");
    }
}

mod text_export_settings_tests {
    use ffdec_lib::flash::exporters::settings::text_export_settings::TextExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(TextExportSettings::EXPORT_FOLDER_NAME, "texts");
    }
}
