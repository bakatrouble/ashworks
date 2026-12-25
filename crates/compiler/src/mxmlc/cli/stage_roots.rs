//! Staging root helpers: the source-path package rule, the driver source
//! path, and theme-root sorting (extracted from [`super::stage`] so that
//! file stays under the layout cap; behavior is unchanged).

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use ash_config::TokenContext;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{
    NamespaceManifests, ReportedCode, ReportedSeverity, Source, SourcePath, SwcLibpath, SymbolTable,
};

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use super::diagnostics;
use super::framework;
use crate::mxmlc::staging;

/// Externally-visible-definition census of `text`, mirroring the
/// flex-compiler-core `class_file` rules: `(total definitions including
/// duplicates, distinct names, first occurrence kept)`. `None` when
/// the text does not parse (syntax diagnostics own that file).
fn visible_census(text: &str) -> Option<(usize, Vec<String>)> {
    use ash_asc_parser::ast::{PackageItem, StmtKind};
    fn push_visible(visible: &mut Vec<String>, name: &str) {
        if !visible.iter().any(|v| v == name) {
            visible.push(name.to_string());
        }
    }
    let program = ash_asc_parser::parser::parse(text).ok()?;
    let mut total = 0usize;
    let mut visible: Vec<String> = Vec::new();
    for pkg in &program.packages {
        for item in &pkg.items {
            let PackageItem::Stmt(stmt) = item else {
                continue;
            };
            match &stmt.as_ref().kind {
                StmtKind::Class(decl) => {
                    total += 1;
                    push_visible(&mut visible, &decl.name);
                }
                StmtKind::Interface(decl) => {
                    total += 1;
                    push_visible(&mut visible, &decl.name);
                }
                StmtKind::Function(def) => {
                    if let Some(name) = &def.name {
                        total += 1;
                        push_visible(&mut visible, name);
                    }
                }
                StmtKind::NamespaceDef { name, .. } => {
                    total += 1;
                    push_visible(&mut visible, name);
                }
                StmtKind::Var(def) => {
                    for binding in &def.bindings {
                        total += 1;
                        push_visible(&mut visible, &binding.name);
                    }
                }
                _ => {}
            }
        }
    }
    Some((total, visible))
}

/// Source-path package rule (`company-vo` shape): a packaged definition
/// must live under its package directory; the single-file stage copies
/// only the basename, so any `package a.b` file fails like the reference.
///
/// Precedence (Java `CompilerAPI.analyze` phase 1): the file-spec
/// checks run only when `analyze1` logged no errors and the census is
/// exactly one definition — semantic duplicate-definition errors and
/// census failures (`MoreThanOneDefinition`/`MustHaveOneDefinition`)
/// win over `WrongPackageName`; with exactly one definition the
/// package and stem mismatches are both logged. This check therefore
/// defers to those diagnostics (duplicate names or census != 1) and
/// co-reports a stem mismatch alongside the package error.
pub(crate) fn check_package_rule(
    target: &str,
    mime: &str,
    text: &str,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&super::driver_typed::DiagnosticCollector>,
) -> Result<(), ExitCode> {
    if mime != ash_resolve::mime::AS {
        return Ok(());
    }
    // `as_package_of` runs twice (probe is a cheap scan); clarity over
    // cleverness here.
    let probe = diagnostics::as_package_of(text);
    if let diagnostics::PackageProbe::Package(package) = probe
        && !package.is_empty()
    {
        let expect = format!("{}.as", package.replace('.', "/"));
        if !target.replace('\\', "/").ends_with(&expect) {
            let census = visible_census(text);
            if let Some((total, visible)) = &census
                && (*total > visible.len() || visible.len() != 1)
            {
                // Duplicate-definition or census diagnostics own this
                // file (they precede the package check in phase 1).
                return Ok(());
            }
            let block = DiagnosticBlock::file_line(
                target,
                ReportedSeverity::Error,
                format!("A file found in a source-path must have the same package structure '', as the definition's package, '{package}'."),
            )
            .with_code(ReportedCode::Validation);
            let _ = writeln!(stderr, "{}", block.render());
            super::driver_typed::collect_block(records, &block);
            let stem = Path::new(target)
                .file_stem()
                .map_or_default(|stem| stem.to_string_lossy().into_owned());
            let stem_mismatch_name = census
                .as_ref()
                .and_then(|(_, visible)| visible.first())
                .filter(|name| !stem.is_empty() && stem != **name);
            if let Some(name) = stem_mismatch_name {
                let block = DiagnosticBlock::file_line(
                    target,
                    ReportedSeverity::Error,
                    format!("A file found in a source-path '{stem}' must have the same name as the class definition inside the file '{name}'."),
                )
                .with_code(ReportedCode::Validation);
                let _ = writeln!(stderr, "{}", block.render());
                super::driver_typed::collect_block(records, &block);
                return Err(ExitCode::from(2));
            }
            return Err(ExitCode::from(1));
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
    args: &MxmlcArgs,
    extra: &staging::ExtraConfig,
    tokens: &TokenContext,
    locales: &[String],
    allow_overlap: bool,
) -> SourcePath {
    let parent = Path::new(target)
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map_or_else(
            || ".".to_string(),
            |parent| parent.to_string_lossy().into_owned(),
        );
    let cli_paths: Vec<String> = args.paths.source_path_values();
    // `source_path_dirs` puts the parent first and dedups declared
    // entries against it; split it back out so intake mirrors Java
    // (declared ingest, then unchecked-or-covered parent).
    let mut dirs = staging::paths::source_path_dirs(
        &parent,
        &cli_paths,
        &extra.source_path,
        &tokens.flexlib,
        locales,
    );
    let parent_entry = dirs.remove(0);
    SourcePath::from_directories_and_parent(parent_entry, dirs, allow_overlap)
}

/// Sort staged theme files: `.css` files compile as extra roots, `.swc`
/// files link statically, anything else is a warning.
pub(crate) fn sort_theme_roots(
    theme_files: &[PathBuf],
    stderr: &mut dyn std::fmt::Write,
    records: Option<&super::driver_typed::DiagnosticCollector>,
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
            Some("css") => css_roots.push(Source::file(theme, ash_resolve::mime::CSS)),
            Some("swc") => theme_swcs.push(theme.clone()),
            _ => {
                let block = DiagnosticBlock::lower_warning(format!(
                    "unsupported theme file (only .css/.swc staged): {}",
                    theme.display()
                ))
                .with_code(ReportedCode::Config);
                let _ = write!(stderr, "{}", block.render());
                super::driver_typed::collect_block(records, &block);
            }
        }
    }
    (css_roots, theme_swcs)
}

/// Staged compile inputs handed from `stage` to `drive`.
pub(crate) struct Staged {
    pub(crate) extra: staging::ExtraConfig,
    pub(crate) locales: Vec<String>,
    pub(crate) pre_probe: Vec<DiagnosticBlock>,
    pub(crate) roots: Vec<Source>,
    pub(crate) theme_files: Vec<PathBuf>,
    pub(crate) libpath: Option<SwcLibpath>,
    pub(crate) framework_inputs: Option<Arc<framework::FrameworkInputs>>,
    pub(crate) symbols: SymbolTable,
    pub(crate) source_path: SourcePath,
    /// Strict `-frames.frame` entries (config + CLI merged).
    pub(crate) frames: Vec<staging::FrameEntry>,
    /// Dynamic RSL link entries (empty when statically linked).
    pub(crate) rsl_links: Vec<ash_linker::RslLink>,
    /// `true` when dynamic RSLs are configured (loader `Required RSLs:`).
    pub(crate) rsl_configured: bool,
    /// Bare runtime URLs printed under `Required RSLs:` with a loader.
    pub(crate) runtime_urls: Vec<String>,
    /// Seeded SWCs whose minimum version exceeds compatibility.
    pub(crate) swc_version_offenders: Vec<(String, String)>,
    /// Compatibility version string for the dependency check.
    pub(crate) compat_version: String,
    /// Namespace manifests for CSS qualified type-selector resolution.
    pub(crate) manifests: NamespaceManifests,
    /// AS3 lint warning blocks buffered at stage time: the reference
    /// Lint pass runs only on a clean analyze (`As3Compiler.java:
    /// 792-811`), so stage warnings print only after the driver
    /// compile succeeds.
    pub(crate) pending_warnings: Vec<DiagnosticBlock>,
}
