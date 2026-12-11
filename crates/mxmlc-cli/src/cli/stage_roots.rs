//! Staging root helpers: the source-path package rule, the driver source
//! path, and theme-root sorting (extracted from [`super::stage`] so that
//! file stays under the layout cap; behavior is unchanged).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flex_compiler_core::{Source, SourcePath};
use flex_config::TokenContext;

use super::args::Args;
use super::diagnostics;
use crate::staging;

/// Source-path package rule (`company-vo` shape): a packaged definition
/// must live under its package directory; the single-file stage copies
/// only the basename, so any `package a.b` file fails like the reference.
pub(crate) fn check_package_rule(
    target: &str,
    mime: &str,
    text: &str,
    stderr: &mut dyn std::fmt::Write,
) -> Result<(), ExitCode> {
    if mime != flex_compiler_core::mime::AS {
        return Ok(());
    }
    // `as_package_of` runs twice (probe is a cheap scan); clarity over
    // cleverness here.
    let probe = diagnostics::as_package_of(text);
    if let diagnostics::PackageProbe::Package(package) = probe {
        if !package.is_empty() {
            let expect = format!("{}.as", package.replace('.', "/"));
            if !target.replace('\\', "/").ends_with(&expect) {
                let _ = writeln!(
                    stderr,
                    "{target}: Error: A file found in a source-path must have the same package structure '', as the definition's package, '{package}'."
                );
                return Err(ExitCode::from(1));
            }
        }
    }
    Ok(())
}

/// Driver source path: the target's own directory first (Java
/// `addApplicationParentToSourcePath`), then the expanded `-source-path`
/// entries (CLI first, then each config layer) — package-structured
/// sibling pulls beyond the parent dir.
pub(crate) fn build_source_path(
    target: &str,
    args: &Args,
    extra: &staging::ExtraConfig,
    tokens: &TokenContext,
    locales: &[String],
) -> SourcePath {
    let parent = Path::new(target)
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map_or_else(
            || ".".to_string(),
            |parent| parent.to_string_lossy().into_owned(),
        );
    let mut cli_paths: Vec<String> = args.source_path.clone();
    cli_paths.extend(args.swc.compiler_source_path.clone());
    SourcePath {
        directories: staging::paths::source_path_dirs(
            &parent,
            &cli_paths,
            &extra.source_path,
            &tokens.flexlib,
            locales,
        ),
        allow_overlap: false,
    }
}

/// Sort staged theme files: `.css` files compile as extra roots, `.swc`
/// files link statically, anything else is a warning.
pub(crate) fn sort_theme_roots(
    theme_files: &[PathBuf],
    stderr: &mut dyn std::fmt::Write,
) -> (Vec<Source>, Vec<PathBuf>) {
    let mut css_roots = Vec::new();
    let mut theme_swcs: Vec<PathBuf> = Vec::new();
    for theme in theme_files {
        match theme
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("css") => css_roots.push(Source::file(theme, flex_compiler_core::mime::CSS)),
            Some("swc") => theme_swcs.push(theme.clone()),
            _ => {
                let _ = writeln!(
                    stderr,
                    "warning: unsupported theme file (only .css/.swc staged): {}",
                    theme.display()
                );
            }
        }
    }
    (css_roots, theme_swcs)
}
