//! File-layer model and application for the FLEX-316 slice-2
//! sections (see [`super::sections`]): serde shapes mirror the
//! Java `flex-config.xml` schema (child-element names from the
//! strict schema table, `strict/schema.generated.rs`), and
//! [`super::FlexConfig::apply_file_sections`] folds one parsed
//! file layer into the typed sections. Composite file forms
//! (namespaces, frames, RSL paths, localized metadata) fold to
//! the CLI occurrence strings (comma-joined child texts), the
//! same representation the derive groups carry.

use super::file_model::FileConfig;
use super::file_shapes::{
    LocalizedXml, apply_bool, apply_list, apply_string, apply_texts, joined, joined_lists,
};
use super::{ConfigError, FlexConfig, Source, TokenContext, Tracked};

impl FlexConfig {
    /// File layer for the slice-2 sections (compiler additions
    /// and the non-`compiler` sections). Runs before the original
    /// `compiler` block in `apply_file`; the sections are
    /// disjoint, so layering order inside one file is immaterial.
    pub(crate) fn apply_file_sections(
        &mut self,
        parsed: &FileConfig,
        tokens: &TokenContext,
    ) -> Result<(), ConfigError> {
        self.apply_file_compiler_sections(parsed, tokens)?;
        self.apply_file_top_sections(parsed, tokens)
    }

    fn apply_file_compiler_sections(
        &mut self,
        parsed: &FileConfig,
        tokens: &TokenContext,
    ) -> Result<(), ConfigError> {
        let Some(compiler) = &parsed.compiler else {
            return Ok(());
        };
        let c = &mut self.compiler;
        for (slot, value, name) in [
            (
                &mut c.compress,
                compiler.compress.as_deref(),
                "compiler.compress",
            ),
            (&mut c.doc, compiler.doc.as_deref(), "compiler.doc"),
            (
                &mut c.enable_runtime_design_layers,
                compiler.enable_runtime_design_layers.as_deref(),
                "compiler.enable-runtime-design-layers",
            ),
            (
                &mut c.isolate_styles,
                compiler.isolate_styles.as_deref(),
                "compiler.isolate-styles",
            ),
            (
                &mut c.keep_all_type_selectors,
                compiler.keep_all_type_selectors.as_deref(),
                "compiler.keep-all-type-selectors",
            ),
            (
                &mut c.keep_generated_signatures,
                compiler.keep_generated_signatures.as_deref(),
                "compiler.keep-generated-signatures",
            ),
            (
                &mut c.report_invalid_styles_as_warnings,
                compiler.report_invalid_styles_as_warnings.as_deref(),
                "compiler.report-invalid-styles-as-warnings",
            ),
            (
                &mut c.show_invalid_css_property_warnings,
                compiler.show_invalid_css_property_warnings.as_deref(),
                "compiler.show-invalid-css-property-warnings",
            ),
            (
                &mut c.resource_hack,
                compiler.resource_hack.as_deref(),
                "compiler.resource-hack",
            ),
            (
                &mut c.incremental,
                compiler.incremental.as_deref(),
                "compiler.incremental",
            ),
        ] {
            apply_bool(slot, value, name)?;
        }
        apply_string(
            &mut c.actionscript_file_encoding,
            compiler.actionscript_file_encoding.as_deref(),
        );
        apply_string(&mut c.context_root, compiler.context_root.as_deref());
        apply_string(
            &mut c.minimum_supported_version,
            compiler.minimum_supported_version.as_deref(),
        );
        apply_string(
            &mut c.signature_directory,
            compiler.signature_directory.as_deref(),
        );
        apply_string(&mut c.preloader, compiler.preloader.as_deref());
        if let Some(defines) = &compiler.define {
            let values: Vec<String> = defines
                .iter()
                .filter_map(|d| {
                    let mut parts = vec![d.name.clone()];
                    parts.extend(d.value.iter().cloned().map(Some));
                    joined(&parts)
                })
                .collect();
            if !values.is_empty() {
                c.define = Tracked::new(values, Source::File);
            }
        }
        if let Some(services) = &compiler.services {
            apply_texts(&mut c.services, services.clone());
        }
        self.apply_file_compiler_lists(parsed, tokens);
        self.apply_file_compiler_composites(parsed, tokens)
    }

    fn apply_file_compiler_lists(&mut self, parsed: &FileConfig, tokens: &TokenContext) {
        let Some(compiler) = &parsed.compiler else {
            return;
        };
        let c = &mut self.compiler;
        apply_list(
            &mut c.defaults_css_files,
            compiler.defaults_css_files.clone(),
            tokens,
        );
        apply_list(&mut c.source_path, compiler.source_path.clone(), tokens);
        apply_list(&mut c.theme, compiler.theme.clone(), tokens);
        apply_list(
            &mut c.external_library_path,
            compiler.external_library_path.clone(),
            tokens,
        );
        apply_list(
            &mut c.include_libraries,
            compiler.include_libraries.clone(),
            tokens,
        );
    }

    fn apply_file_compiler_composites(
        &mut self,
        parsed: &FileConfig,
        tokens: &TokenContext,
    ) -> Result<(), ConfigError> {
        let Some(compiler) = &parsed.compiler else {
            return Ok(());
        };
        let c = &mut self.compiler;
        if let Some(fonts) = &compiler.fonts {
            apply_bool(
                &mut c.fonts_flash_type,
                fonts.flash_type.as_deref(),
                "compiler.fonts.flash-type",
            )?;
            apply_list(
                &mut c.fonts_local_font_paths,
                fonts.local_font_paths.clone(),
                tokens,
            );
            if let Some(range) = fonts
                .languages
                .as_ref()
                .and_then(|langs| langs.language_range.as_ref())
                && let Some(value) = joined_lists(&[&range.lang, &range.range])
            {
                c.fonts_language_range = Some(Tracked::new(value, Source::File));
            }
        }
        if let Some(mxml) = &compiler.mxml {
            apply_string(
                &mut c.mxml_compatibility_version,
                mxml.compatibility_version.as_deref(),
            );
            apply_string(
                &mut c.mxml_minimum_supported_version,
                mxml.minimum_supported_version.as_deref(),
            );
            apply_bool(
                &mut c.mxml_qualified_type_selectors,
                mxml.qualified_type_selectors.as_deref(),
                "compiler.mxml.qualified-type-selectors",
            )?;
        }
        if let Some(namespaces) = &compiler.namespaces {
            let values: Vec<String> = namespaces
                .namespace
                .iter()
                .filter_map(|ns| joined(&[ns.uri.clone(), ns.manifest.clone()]))
                .collect();
            if !values.is_empty() {
                c.namespaces_namespace = Tracked::new(values, Source::File);
            }
        }
        Ok(())
    }

    fn apply_file_top_sections(
        &mut self,
        parsed: &FileConfig,
        tokens: &TokenContext,
    ) -> Result<(), ConfigError> {
        let movie = &mut self.movie_defaults;
        apply_bool(
            &mut movie.use_network,
            parsed.use_network.as_deref(),
            "use-network",
        )?;
        apply_string(
            &mut movie.default_background_color,
            parsed.default_background_color.as_deref(),
        );
        apply_string(
            &mut movie.default_frame_rate,
            parsed.default_frame_rate.as_deref(),
        );
        if let Some(pair) = &parsed.default_size {
            let values = pair.values();
            if !values.is_empty() {
                movie.default_size = Some(Tracked::new(values, Source::File));
            }
        }
        if let Some(pair) = &parsed.default_script_limits {
            let values = pair.values();
            if !values.is_empty() {
                movie.default_script_limits = Some(Tracked::new(values, Source::File));
            }
        }
        let swc = &mut self.swc_rsl;
        apply_bool(
            &mut swc.include_inheritance_dependencies_only,
            parsed.include_inheritance_dependencies_only.as_deref(),
            "include-inheritance-dependencies-only",
        )?;
        apply_bool(
            &mut swc.static_link_runtime_shared_libraries,
            parsed.static_link_runtime_shared_libraries.as_deref(),
            "static-link-runtime-shared-libraries",
        )?;
        apply_string(
            &mut swc.resource_bundle_list,
            parsed.resource_bundle_list.as_deref(),
        );
        apply_list(&mut swc.externs, parsed.externs.clone(), tokens);
        apply_list(&mut swc.includes, parsed.includes.clone(), tokens);
        apply_list(
            &mut swc.include_resource_bundles,
            parsed.include_resource_bundles.clone(),
            tokens,
        );
        apply_list(
            &mut swc.runtime_shared_libraries,
            parsed.runtime_shared_libraries.clone(),
            tokens,
        );
        if !parsed.runtime_shared_library_path.is_empty() {
            let values: Vec<String> = parsed
                .runtime_shared_library_path
                .iter()
                .filter_map(|entry| {
                    joined_lists(&[
                        &entry.path_elements,
                        &entry.rsl_urls,
                        &entry.policy_file_urls,
                    ])
                })
                .collect();
            swc.runtime_shared_library_path = Tracked::new(values, Source::File);
        }
        if let Some(settings) = &parsed.runtime_shared_library_settings {
            let values: Vec<String> = settings
                .application_domain
                .iter()
                .filter_map(|entry| joined_lists(&[&entry.path_elements, &entry.targets]))
                .collect();
            if !values.is_empty() {
                swc.rsl_application_domain = Tracked::new(values, Source::File);
            }
        }
        if let Some(frames) = &parsed.frames {
            let values: Vec<String> = frames
                .frame
                .iter()
                .filter_map(|frame| {
                    joined_lists(&[&[frame.label.clone().unwrap_or_default()], &frame.classname])
                })
                .collect();
            if !values.is_empty() {
                swc.frames_frame = Tracked::new(values, Source::File);
            }
        }
        let _ = tokens;
        self.apply_file_top_metadata(parsed)
    }

    fn apply_file_top_metadata(&mut self, parsed: &FileConfig) -> Result<(), ConfigError> {
        if let Some(metadata) = &parsed.metadata {
            let m = &mut self.metadata;
            apply_string(&mut m.title, metadata.title.as_deref());
            apply_string(&mut m.creator, metadata.creator.as_deref());
            apply_string(&mut m.publisher, metadata.publisher.as_deref());
            apply_string(&mut m.date, metadata.date.as_deref());
            apply_string(&mut m.description, metadata.description.as_deref());
            apply_texts(&mut m.language, metadata.language.clone());
            apply_texts(&mut m.contributor, metadata.contributor.clone());
            let localized = |entries: &[LocalizedXml], key: bool| -> Vec<String> {
                entries
                    .iter()
                    .filter_map(|entry| {
                        let first = if key { &entry.title } else { &entry.text };
                        joined_lists(&[&[first.clone().unwrap_or_default()], &entry.lang])
                    })
                    .collect()
            };
            let titles = localized(&metadata.localized_title, true);
            if !titles.is_empty() {
                m.localized_title = Tracked::new(titles, Source::File);
            }
            let descs = localized(&metadata.localized_description, false);
            if !descs.is_empty() {
                m.localized_description = Tracked::new(descs, Source::File);
            }
        }
        apply_string(&mut self.tools_locale, parsed.tools_locale.as_deref());
        apply_string(&mut self.projector, parsed.projector.as_deref());
        apply_string(&mut self.raw_metadata, parsed.raw_metadata.as_deref());
        apply_bool(
            &mut self.generate_frame_loader,
            parsed.generate_frame_loader.as_deref(),
            "generate-frame-loader",
        )?;
        if let Some(licenses) = &parsed.licenses {
            let values: Vec<String> = licenses
                .license
                .iter()
                .filter_map(|license| {
                    joined(&[license.product.clone(), license.serial_number.clone()])
                })
                .collect();
            if !values.is_empty() {
                self.licenses_license = Tracked::new(values, Source::File);
            }
        }
        Ok(())
    }
}
