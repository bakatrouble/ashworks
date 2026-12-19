//! Dump arms for the FLEX-316 slice-2 top-level sections
//! (movie defaults, SWC/RSL, metadata, flat singles): see
//! `dump_sections` for the guarding rules.

use super::FlexConfig;
use super::dump_helpers::{
    is_set, render_composite, render_frame, replace_bool_when_set, replace_in_section,
    replace_rsl_paths, replace_string_when_set, replace_when_set, switch_composite, switch_list,
    switch_repeated, switch_string,
};
use super::file::switch_bool;

pub(crate) fn apply_top(out: &mut String, config: &FlexConfig) {
    apply_top_scalars(out, config);
    apply_top_lists(out, config);
}

fn apply_top_scalars(out: &mut String, config: &FlexConfig) {
    switch_bool(
        out,
        "include-inheritance-dependencies-only",
        "include-inheritance-dependencies-only",
        3,
        &config.swc_rsl.include_inheritance_dependencies_only,
    );
    switch_bool(
        out,
        "generate-frame-loader",
        "generate-frame-loader",
        3,
        &config.generate_frame_loader,
    );
    // Bools, element form in the template.
    replace_bool_when_set(out, "use-network", &config.movie_defaults.use_network);
    replace_bool_when_set(
        out,
        "static-link-runtime-shared-libraries",
        &config.swc_rsl.static_link_runtime_shared_libraries,
    );
    // String singles, usage form (top-level).
    for (name, fullname, indent, value) in [
        ("date", "metadata.date", 6, config.metadata.date.as_ref()),
        (
            "raw-metadata",
            "raw-metadata",
            3,
            config.raw_metadata.as_ref(),
        ),
        (
            "resource-bundle-list",
            "resource-bundle-list",
            3,
            config.swc_rsl.resource_bundle_list.as_ref(),
        ),
        (
            "tools-locale",
            "tools-locale",
            3,
            config.tools_locale.as_ref(),
        ),
        ("projector", "projector", 3, config.projector.as_ref()),
    ] {
        switch_string(out, name, fullname, indent, value);
    }
    // String singles, element form.
    replace_string_when_set(
        out,
        "default-background-color",
        config.movie_defaults.default_background_color.as_ref(),
    );
    replace_string_when_set(
        out,
        "default-frame-rate",
        config.movie_defaults.default_frame_rate.as_ref(),
    );
    for (name, value) in [
        ("creator", config.metadata.creator.as_ref()),
        ("description", config.metadata.description.as_ref()),
        ("publisher", config.metadata.publisher.as_ref()),
        ("title", config.metadata.title.as_ref()),
    ] {
        if let Some(tracked) = value
            && is_set(tracked)
        {
            replace_in_section(out, "<metadata>", name, &tracked.value.clone());
        }
    }
    // Pairs (element-form children).
    if let Some(pair) = config.movie_defaults.default_size.as_ref()
        && is_set(pair)
    {
        if let Some(width) = pair.value.first() {
            replace_when_set(out, "width", width);
        }
        if let Some(height) = pair.value.get(1) {
            replace_when_set(out, "height", height);
        }
    }
    if let Some(pair) = config.movie_defaults.default_script_limits.as_ref()
        && is_set(pair)
    {
        if let Some(depth) = pair.value.first() {
            replace_when_set(out, "max-recursion-depth", depth);
        }
        if let Some(time) = pair.value.get(1) {
            replace_when_set(out, "max-execution-time", time);
        }
    }
}

fn apply_top_lists(out: &mut String, config: &FlexConfig) {
    switch_list(
        out,
        "externs",
        "symbol",
        "externs",
        3,
        &config.swc_rsl.externs,
    );
    switch_list(
        out,
        "includes",
        "symbol",
        "includes",
        3,
        &config.swc_rsl.includes,
    );
    switch_list(
        out,
        "include-resource-bundles",
        "bundle",
        "include-resource-bundles",
        3,
        &config.swc_rsl.include_resource_bundles,
    );
    switch_list(
        out,
        "runtime-shared-libraries",
        "url",
        "runtime-shared-libraries",
        3,
        &config.swc_rsl.runtime_shared_libraries,
    );
    switch_repeated(
        out,
        "contributor",
        "metadata.contributor",
        6,
        &config.metadata.contributor,
    );
    apply_top_composites(out, config);
}

fn apply_top_composites(out: &mut String, config: &FlexConfig) {
    switch_composite(
        out,
        "frames.frame",
        6,
        &config.swc_rsl.frames_frame,
        render_frame,
    );
    switch_composite(
        out,
        "metadata.localized-title",
        6,
        &config.metadata.localized_title,
        render_composite("localized-title", "title", "lang"),
    );
    switch_composite(
        out,
        "metadata.localized-description",
        6,
        &config.metadata.localized_description,
        render_composite("localized-description", "text", "lang"),
    );
    switch_composite(
        out,
        "runtime-shared-library-settings.application-domain",
        6,
        &config.swc_rsl.rsl_application_domain,
        render_composite(
            "application-domain",
            "path-element",
            "application-domain-target",
        ),
    );
    let language = &config.metadata.language;
    if is_set(language) && !language.value.is_empty() {
        let rendered: Vec<String> = language
            .value
            .iter()
            .map(|code| format!("      <language>{code}</language>\n"))
            .collect();
        if let Some(at) = out.find("<language>") {
            let line_start = out[..at].rfind('\n').map_or(0, |nl| nl + 1);
            let line_end = at + out[at..].find('\n').unwrap_or(0) + 1;
            if out[line_start..line_end].contains("</language>") {
                out.replace_range(line_start..line_end, &rendered.concat());
            }
        }
    }
    replace_rsl_paths(out, &config.swc_rsl.runtime_shared_library_path);
    // `metadata.language`: repeated elements inside `<metadata>`.
    let language = &config.metadata.language;
    if is_set(language) && !language.value.is_empty() {
        let rendered: Vec<String> = language
            .value
            .iter()
            .map(|code| format!("      <language>{code}</language>\n"))
            .collect();
        if let Some(at) = out.find("<language>") {
            let line_start = out[..at].rfind('\n').map_or(0, |nl| nl + 1);
            let line_end = at + out[at..].find('\n').unwrap_or(0) + 1;
            if out[line_start..line_end].contains("</language>") {
                out.replace_range(line_start..line_end, &rendered.concat());
            }
        }
    }
}
