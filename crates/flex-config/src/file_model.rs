//! `flex-config.xml` serde model: top-level and `compiler`
//! shapes for the covered subset plus the FLEX-316 slice-2
//! sections (section sub-shapes in `file_shapes`; application
//! in `file_sections`). Split from `file` for the layout cap.

use serde::Deserialize;

use super::file::{parse_bool, parse_int};
use super::{ConfigError, FlexConfig, Source, Tracked};

#[derive(Debug, Deserialize, Default)]
#[serde(rename = "flex-config")]
pub(crate) struct FileConfig {
    #[serde(rename = "target-player", default)]
    pub(crate) target_player: Option<String>,
    #[serde(rename = "swf-version", default)]
    pub(crate) swf_version: Option<String>,
    #[serde(default)]
    pub(crate) benchmark: Option<String>,
    #[serde(rename = "benchmark-compiler-details", default)]
    pub(crate) benchmark_compiler_details: Option<String>,
    #[serde(default)]
    pub(crate) compiler: Option<CompilerXml>,
    // Slice-2 top-level sections (shapes in `file_sections`).
    #[serde(rename = "default-background-color", default)]
    pub(crate) default_background_color: Option<String>,
    #[serde(rename = "default-frame-rate", default)]
    pub(crate) default_frame_rate: Option<String>,
    #[serde(rename = "default-script-limits", default)]
    pub(crate) default_script_limits: Option<super::file_shapes::PairXml>,
    #[serde(rename = "default-size", default)]
    pub(crate) default_size: Option<super::file_shapes::PairXml>,
    #[serde(default)]
    pub(crate) externs: Option<ListXml>,
    #[serde(default)]
    pub(crate) frames: Option<super::file_shapes::FramesXml>,
    #[serde(rename = "generate-frame-loader", default)]
    pub(crate) generate_frame_loader: Option<String>,
    #[serde(rename = "include-inheritance-dependencies-only", default)]
    pub(crate) include_inheritance_dependencies_only: Option<String>,
    #[serde(rename = "include-resource-bundles", default)]
    pub(crate) include_resource_bundles: Option<ListXml>,
    #[serde(default)]
    pub(crate) includes: Option<ListXml>,
    #[serde(default)]
    pub(crate) licenses: Option<super::file_shapes::LicensesXml>,
    #[serde(default)]
    pub(crate) metadata: Option<super::file_shapes::MetadataXml>,
    #[serde(default)]
    pub(crate) projector: Option<String>,
    #[serde(rename = "raw-metadata", default)]
    pub(crate) raw_metadata: Option<String>,
    #[serde(rename = "resource-bundle-list", default)]
    pub(crate) resource_bundle_list: Option<String>,
    #[serde(rename = "runtime-shared-libraries", default)]
    pub(crate) runtime_shared_libraries: Option<ListXml>,
    #[serde(rename = "runtime-shared-library-path", default)]
    pub(crate) runtime_shared_library_path: Vec<super::file_shapes::RslPathXml>,
    #[serde(rename = "runtime-shared-library-settings", default)]
    pub(crate) runtime_shared_library_settings: Option<super::file_shapes::RslSettingsXml>,
    #[serde(rename = "static-link-runtime-shared-libraries", default)]
    pub(crate) static_link_runtime_shared_libraries: Option<String>,
    #[serde(rename = "tools-locale", default)]
    pub(crate) tools_locale: Option<String>,
    #[serde(rename = "use-network", default)]
    pub(crate) use_network: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct CompilerXml {
    #[serde(default)]
    pub(crate) accessible: Option<String>,
    #[serde(default)]
    pub(crate) strict: Option<String>,
    #[serde(rename = "allow-source-path-overlap", default)]
    pub(crate) allow_source_path_overlap: Option<String>,
    #[serde(default)]
    pub(crate) as3: Option<String>,
    #[serde(default)]
    pub(crate) es: Option<String>,
    #[serde(default)]
    pub(crate) optimize: Option<String>,
    #[serde(rename = "omit-trace-statements", default)]
    pub(crate) omit_trace_statements: Option<String>,
    #[serde(default)]
    pub(crate) debug: Option<String>,
    #[serde(rename = "advanced-telemetry", default)]
    pub(crate) advanced_telemetry: Option<String>,
    #[serde(default)]
    pub(crate) mobile: Option<String>,
    #[serde(rename = "show-actionscript-warnings", default)]
    pub(crate) show_actionscript_warnings: Option<String>,
    #[serde(rename = "show-binding-warnings", default)]
    pub(crate) show_binding_warnings: Option<String>,
    #[serde(rename = "show-deprecation-warnings", default)]
    pub(crate) show_deprecation_warnings: Option<String>,
    #[serde(rename = "keep-generated-actionscript", default)]
    pub(crate) keep_generated_actionscript: Option<String>,
    // Slice-2 `compiler.*` additions (shapes in `file_sections`).
    #[serde(rename = "actionscript-file-encoding", default)]
    pub(crate) actionscript_file_encoding: Option<String>,
    #[serde(default)]
    pub(crate) compress: Option<String>,
    #[serde(rename = "context-root", default)]
    pub(crate) context_root: Option<String>,
    #[serde(rename = "defaults-css-files", default)]
    pub(crate) defaults_css_files: Option<ListXml>,
    #[serde(default)]
    pub(crate) define: Option<Vec<super::file_shapes::DefineXml>>,
    #[serde(default)]
    pub(crate) doc: Option<String>,
    #[serde(rename = "enable-runtime-design-layers", default)]
    pub(crate) enable_runtime_design_layers: Option<String>,
    #[serde(rename = "external-library-path", default)]
    pub(crate) external_library_path: Option<ListXml>,
    #[serde(default)]
    pub(crate) fonts: Option<super::file_shapes::FontsXml>,
    #[serde(rename = "include-libraries", default)]
    pub(crate) include_libraries: Option<ListXml>,
    #[serde(default)]
    pub(crate) incremental: Option<String>,
    #[serde(rename = "isolate-styles", default)]
    pub(crate) isolate_styles: Option<String>,
    #[serde(rename = "keep-all-type-selectors", default)]
    pub(crate) keep_all_type_selectors: Option<String>,
    #[serde(rename = "keep-generated-signatures", default)]
    pub(crate) keep_generated_signatures: Option<String>,
    #[serde(rename = "minimum-supported-version", default)]
    pub(crate) minimum_supported_version: Option<String>,
    #[serde(default)]
    pub(crate) mxml: Option<super::file_shapes::MxmlXml>,
    #[serde(default)]
    pub(crate) namespaces: Option<super::file_shapes::NamespacesXml>,
    #[serde(default)]
    pub(crate) preloader: Option<String>,
    #[serde(rename = "report-invalid-styles-as-warnings", default)]
    pub(crate) report_invalid_styles_as_warnings: Option<String>,
    #[serde(rename = "resource-hack", default)]
    pub(crate) resource_hack: Option<String>,
    #[serde(default)]
    pub(crate) services: Option<Vec<String>>,
    #[serde(rename = "show-invalid-css-property-warnings", default)]
    pub(crate) show_invalid_css_property_warnings: Option<String>,
    #[serde(rename = "signature-directory", default)]
    pub(crate) signature_directory: Option<String>,
    #[serde(rename = "source-path", default)]
    pub(crate) source_path: Option<ListXml>,
    #[serde(default)]
    pub(crate) theme: Option<ListXml>,
    // `<locale>` is intentionally not modelled here: repeated
    // elements are duplicate-field errors for serde, while the
    // reference folds every occurrence (`scan_locale_occurrences`).
    #[serde(rename = "library-path", default)]
    pub(crate) library_path: Option<ListXml>,
}

/// A list wrapper accepting either repeated `<path-element>`/`<locale-element>`
/// children (SDK style) or bare repeated text.
#[derive(Debug, Clone, Deserialize, Default)]
pub(crate) struct ListXml {
    #[serde(rename = "path-element", default)]
    pub(crate) path_elements: Vec<String>,
    #[serde(rename = "locale-element", default)]
    pub(crate) locale_elements: Vec<String>,
    #[serde(default)]
    pub(crate) symbol: Vec<String>,
    #[serde(default)]
    pub(crate) bundle: Vec<String>,
    #[serde(default)]
    pub(crate) url: Vec<String>,
    #[serde(default)]
    pub(crate) library: Vec<String>,
    #[serde(default)]
    pub(crate) filename: Vec<String>,
    #[serde(rename = "$text", default)]
    pub(crate) text: Option<String>,
}

impl ListXml {
    pub(crate) fn file_elements(self) -> Vec<String> {
        self.elements()
    }

    fn elements(self) -> Vec<String> {
        let mut out: Vec<String> = self
            .path_elements
            .into_iter()
            .chain(self.locale_elements)
            .chain(self.symbol)
            .chain(self.bundle)
            .chain(self.url)
            .chain(self.library)
            .chain(self.filename)
            .map(|e| e.trim().to_string())
            .filter(|e| !e.is_empty())
            .collect();
        if out.is_empty()
            && let Some(text) = self.text
        {
            let text = text.trim().to_string();
            if !text.is_empty() {
                out.push(text);
            }
        }
        out
    }
}

impl FlexConfig {
    /// Top-level (non-`compiler`) scalar elements of one file layer:
    /// `target-player`, `swf-version`, `benchmark`,
    /// `benchmark-compiler-details` (Java `Configuration` vars).
    pub(crate) fn apply_file_top_level(&mut self, parsed: &FileConfig) -> Result<(), ConfigError> {
        if let Some(v) = &parsed.target_player {
            self.target_player = Tracked::new(v.trim().to_string(), Source::File);
        }
        if let Some(v) = &parsed.swf_version {
            self.swf_version = Tracked::new(v.trim().to_string(), Source::File);
        }
        // `<benchmark>` bool (missing/wrong shape errors like the
        // `compiler.*` bools).
        if let Some(v) = parsed.benchmark.as_deref() {
            self.benchmark = Tracked::new(parse_bool("benchmark", v)?, Source::File);
        }
        if let Some(v) = &parsed.benchmark_compiler_details {
            let details = parse_int("benchmark-compiler-details", v)?;
            self.benchmark_compiler_details = Tracked::new(details, Source::File);
        }
        Ok(())
    }
}
