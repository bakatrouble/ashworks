//! Dump arms for the FLEX-316 slice-2 `compiler` section
//! (see `super::sections`): every renderer is guarded on
//! `source != Defaults`, so a config that never sets a slice-2
//! variable dumps byte-identically to the pre-slice template
//! rendering. Application split: compiler arms here, top-level
//! arms in `dump_top`, renderers in `dump_helpers`.

use super::dump_helpers::{
    render_composite, render_define, replace_list_when_set, replace_namespaces, switch_composite,
    switch_list, switch_repeated, switch_string,
};
use super::file::switch_bool;
use super::{FlexConfig, Source, Tracked};

/// Dump arms for every slice-2 variable (see module doc).
pub(crate) fn apply(out: &mut String, config: &FlexConfig) {
    apply_compiler_bools(out, config);
    apply_compiler_strings(out, config);
    apply_compiler_lists(out, config);
    crate::dump_top::apply_top(out, config);
}

fn apply_compiler_bools(out: &mut String, config: &FlexConfig) {
    let c = &config.compiler;
    // Bools, usage form (switch_bool no-ops without a block).
    for (name, fullname, indent, tracked) in [
        ("compress", "compiler.compress", 6, &c.compress),
        ("doc", "compiler.doc", 6, &c.doc),
        (
            "enable-runtime-design-layers",
            "compiler.enable-runtime-design-layers",
            6,
            &c.enable_runtime_design_layers,
        ),
        (
            "isolate-styles",
            "compiler.isolate-styles",
            6,
            &c.isolate_styles,
        ),
        (
            "keep-all-type-selectors",
            "compiler.keep-all-type-selectors",
            6,
            &c.keep_all_type_selectors,
        ),
        (
            "keep-generated-signatures",
            "compiler.keep-generated-signatures",
            6,
            &c.keep_generated_signatures,
        ),
        (
            "report-invalid-styles-as-warnings",
            "compiler.report-invalid-styles-as-warnings",
            6,
            &c.report_invalid_styles_as_warnings,
        ),
        (
            "resource-hack",
            "compiler.resource-hack",
            6,
            &c.resource_hack,
        ),
        ("incremental", "compiler.incremental", 6, &c.incremental),
        (
            "flash-type",
            "compiler.fonts.flash-type",
            9,
            &c.fonts_flash_type,
        ),
        (
            "qualified-type-selectors",
            "compiler.mxml.qualified-type-selectors",
            9,
            &c.mxml_qualified_type_selectors,
        ),
    ] {
        switch_bool(out, name, fullname, indent, tracked);
    }
    switch_bool(
        out,
        "show-invalid-css-property-warnings",
        "compiler.show-invalid-css-property-warnings",
        6,
        &c.show_invalid_css_property_warnings,
    );
}

fn apply_compiler_strings(out: &mut String, config: &FlexConfig) {
    let c = &config.compiler;
    // String singles, usage form.
    for (name, fullname, indent, value) in [
        (
            "context-root",
            "compiler.context-root",
            6,
            c.context_root.as_ref(),
        ),
        (
            "actionscript-file-encoding",
            "compiler.actionscript-file-encoding",
            6,
            c.actionscript_file_encoding.as_ref(),
        ),
        (
            "minimum-supported-version",
            "compiler.minimum-supported-version",
            6,
            c.minimum_supported_version.as_ref(),
        ),
        (
            "compatibility-version",
            "compiler.mxml.compatibility-version",
            9,
            c.mxml_compatibility_version.as_ref(),
        ),
        (
            "minimum-supported-version",
            "compiler.mxml.minimum-supported-version",
            9,
            c.mxml_minimum_supported_version.as_ref(),
        ),
        (
            "signature-directory",
            "compiler.signature-directory",
            6,
            c.signature_directory.as_ref(),
        ),
        ("preloader", "compiler.preloader", 6, c.preloader.as_ref()),
    ] {
        switch_string(out, name, fullname, indent, value);
    }
}

fn apply_compiler_lists(out: &mut String, config: &FlexConfig) {
    let c = &config.compiler;
    // Lists, usage form.
    switch_list(
        out,
        "defaults-css-files",
        "filename",
        "compiler.defaults-css-files",
        6,
        &c.defaults_css_files,
    );
    switch_list(
        out,
        "source-path",
        "path-element",
        "compiler.source-path",
        6,
        &c.source_path,
    );
    switch_list(
        out,
        "include-libraries",
        "library",
        "compiler.include-libraries",
        6,
        &c.include_libraries,
    );
    switch_list(
        out,
        "local-font-paths",
        "path-element",
        "compiler.fonts.local-font-paths",
        9,
        &c.fonts_local_font_paths,
    );
    // Lists, element form.
    replace_list_when_set(
        out,
        "external-library-path",
        "path-element",
        6,
        &c.external_library_path,
    );
    replace_list_when_set(out, "theme", "filename", 6, &c.theme);
    // Repeated singles.
    switch_repeated(out, "services", "compiler.services", 6, &c.services);
    switch_composite(out, "compiler.define", 6, &c.define, render_define);
    let language_range = c.fonts_language_range.as_ref().map_or_else(
        || Tracked::new(Vec::new(), Source::Defaults),
        |tracked| Tracked::new(vec![tracked.value.clone()], tracked.source),
    );
    switch_composite(
        out,
        "compiler.fonts.languages.language-range",
        9,
        &language_range,
        render_composite("language-range", "lang", "range"),
    );
    replace_namespaces(out, &c.namespaces_namespace);
}
