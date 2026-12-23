//! The typed compile request: [`Project`] fields translate to the
//! exact argv forms the `mxmlc` project layer already proved
//! (`--source-path=<v>`, `--compiler.define=<v>`, `--flexlib=<v>`, …;
//! see `crates/compiler/src/mxmlc/cli/project/argv.rs`), then the ordinary
//! CLI pipeline (`ash_compiler::mxmlc::cli::run` / `ash_compiler::compc::run`) does the
//! real compile. Semantic validation (define spellings, file
//! existence, …) stays in the pipeline; only structural misuse of
//! this struct is rejected by the facade (see [`Project::validate`]).

use std::path::{Path, PathBuf};

use crate::compc::args::CompcInvocation;
use crate::compc::args::push_list;
use crate::diagnostics::Diagnostics;
use crate::mxmlc::cli::arg_defs::mxmlc_arg_defs::MxmlcArgs;

/// Which CLI pipeline a project runs through.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TargetKind {
    /// Application SWF via the `mxmlc` pipeline.
    #[default]
    Application,
    /// Library SWC via the `compc` pipeline.
    Library,
}

impl TargetKind {
    /// Stable spelling (`"application"` / `"library"`, the `ashworks.toml`
    /// `kind` values).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Application => "application",
            Self::Library => "library",
        }
    }
}

/// One typed compile request for [`crate::compile`].
///
/// Fields are the common embedder subset; anything else rides
/// [`Project::extra_args`] (raw argv fragments placed before the
/// file-spec, so they must not contain file-specs, `--output`, or
/// watch flags — unbounded modes are not one-shot compiles).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Project {
    /// Application or library pipeline.
    pub kind: TargetKind,
    /// Application main source (`.as`/`.mxml`/`.css`); must be empty
    /// for libraries (use `include_sources`/`include_classes`).
    pub main: PathBuf,
    /// Output path. Application `None` derives `<main>.swf` (the
    /// `-projector` `.exe` derivation is not reachable that way;
    /// projector users set `output`). Library `None` lets `compc`
    /// report its configuration error as a real diagnostic.
    pub output: Option<PathBuf>,
    /// Frameworks directory (`--flexlib`); `None` keeps the pipeline
    /// default resolution.
    pub flexlib: Option<PathBuf>,
    /// Config files (`--load-config`), layered by the pipeline.
    pub load_config: Vec<PathBuf>,
    /// Source-path roots (`--source-path`).
    pub source_path: Vec<PathBuf>,
    /// Library SWC paths (`--compiler.library-path`).
    pub library_path: Vec<PathBuf>,
    /// Extern SWC paths (`--compiler.external-library-path`).
    pub external_library_path: Vec<PathBuf>,
    /// Locales (`--locale`).
    pub locales: Vec<String>,
    /// Defines in `NS::name,value` spelling (`--compiler.define`);
    /// shape errors are the pipeline's real diagnostics.
    pub defines: Vec<String>,
    /// `--debug` when set.
    pub debug: Option<bool>,
    /// `--optimize` when set.
    pub optimize: Option<bool>,
    /// `--strict` when set.
    pub strict: Option<bool>,
    /// `--warnings` when set.
    pub warnings: Option<bool>,
    /// Qualified class names to include (Library only,
    /// `-include-classes`).
    pub include_classes: Vec<String>,
    /// Source files/directories to include (Library only,
    /// `-include-sources`).
    pub include_sources: Vec<PathBuf>,
    /// SWCs to force-include (Library only,
    /// `--compiler.include-libraries`).
    pub include_libraries: Vec<PathBuf>,
    /// Library directory (tree) output instead of a `.swc` archive
    /// (Library only, `-directory=true`); `CompileOutput::bytes`
    /// then carries the `library.swf` payload.
    pub directory: bool,
    /// `--check`: full stage/drive diagnostics, no writes.
    pub check_only: bool,
    /// Raw argv fragments for options without a typed field.
    pub extra_args: Vec<String>,
}

impl Project {
    /// An application project rooted at `main`.
    #[must_use]
    pub fn application(main: impl Into<PathBuf>) -> Self {
        Self {
            kind: TargetKind::Application,
            main: main.into(),
            ..Self::default()
        }
    }

    /// A library project (set `output`, `include_*`, and
    /// `source_path` before compiling).
    #[must_use]
    pub fn library() -> Self {
        Self {
            kind: TargetKind::Library,
            ..Self::default()
        }
    }

    /// Structural validation only: mismatched kind/field combinations
    /// the pipeline cannot meaningfully receive. Everything semantic
    /// is left to the pipeline's own diagnostics.
    pub(crate) fn validate(&self) -> Result<(), Diagnostics> {
        let invalid = |message: &str| Err(Diagnostics::invalid_project(message));
        match self.kind {
            TargetKind::Application => {
                if self.main.as_os_str().is_empty() {
                    return invalid("application project requires a main source");
                }
                if !self.include_classes.is_empty()
                    || !self.include_sources.is_empty()
                    || !self.include_libraries.is_empty()
                {
                    return invalid(
                        "include_classes/include_sources/include_libraries are library-only; \
                         use kind Library",
                    );
                }
                if self.directory {
                    return invalid("directory output is library-only; use kind Library");
                }
            }
            TargetKind::Library => {
                if !self.main.as_os_str().is_empty() {
                    return invalid(
                        "library project must not set main; use include_sources/include_classes",
                    );
                }
            }
        }
        Ok(())
    }

    /// The output path the pipeline will write (derived for
    /// applications without an explicit `output`).
    #[must_use]
    pub fn resolved_output(&self) -> Option<PathBuf> {
        if let Some(output) = &self.output {
            return Some(output.clone());
        }
        match self.kind {
            TargetKind::Application if !self.main.as_os_str().is_empty() => {
                Some(self.main.with_extension("swf"))
            }
            _ => None,
        }
    }

    /// Translate to pipeline argv (crate-internal; the argv shapes
    /// mirror `mxmlc`'s project layer, proven against both CLIs).
    #[must_use]
    pub(crate) fn argv(&self) -> Vec<String> {
        let mut argv: Vec<String> = Vec::new();
        self.push_head(&mut argv);
        self.push_shared(&mut argv);
        if self.kind == TargetKind::Library {
            self.push_library(&mut argv);
        }
        argv.extend(self.extra_args.iter().cloned());
        if self.check_only {
            argv.push("--check".to_string());
        }
        if self.kind == TargetKind::Application {
            argv.push(shown(&self.main));
        }
        argv
    }

    /// Whether the library builder cannot express this project
    /// faithfully: `optimize`/`warnings` have no compc group field
    /// (the argv path rejects them as unknown variables), so
    /// [`crate::compile`] keeps those projects on the argv path.
    /// (`strict` is accepted-and-dropped by compc's conversion,
    /// matching the argv outcome.)
    #[must_use]
    pub(crate) fn library_unsupported_toggles(&self) -> bool {
        self.optimize.is_some() || self.warnings.is_some()
    }

    /// Typed application groups equivalent to [`Project::argv`]
    /// (no argv round-trip on the `extra_args`-free path).
    #[must_use]
    pub(crate) fn application_groups(&self) -> MxmlcArgs {
        let mut args = MxmlcArgs::default();
        args.tokens.flexlib = self.flexlib.as_ref().map(|p| shown(p));
        args.invocation.load_config = self.load_config.iter().map(|p| shown(p)).collect();
        args.output.output = self.resolved_output().map(|p| shown(&p));
        args.paths.source_path = self.source_path.iter().map(|p| shown(p)).collect();
        args.paths.compiler_library_path = self.library_path.iter().map(|p| shown(p)).collect();
        args.paths.compiler_external_library_path = self
            .external_library_path
            .iter()
            .map(|p| shown(p))
            .collect();
        args.paths.locale.clone_from(&self.locales);
        args.compiler.define.clone_from(&self.defines);
        args.compiler.debug = self.debug;
        args.compiler.optimize = self.optimize;
        args.compiler.strict = self.strict;
        args.compiler.warnings = self.warnings;
        args.diagnostics_extras.check = self.check_only.then_some(true);
        args.file_specs = vec![shown(&self.main)];
        args
    }

    /// Typed library groups equivalent to [`Project::argv`]
    /// (comma lists expanded like compc's argv conversion).
    #[must_use]
    pub(crate) fn library_groups(&self) -> CompcInvocation {
        CompcInvocation {
            output: self.output.as_ref().map(|p| shown(p)),
            directory: self.directory,
            include_classes: expanded(
                &self
                    .include_classes
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>(),
            ),
            include_sources: expanded_paths(&self.include_sources),
            include_libraries: expanded_paths(&self.include_libraries),
            external_library_path: expanded_paths(&self.external_library_path),
            library_path: expanded_paths(&self.library_path),
            source_path: expanded_paths(&self.source_path),
            locale: expanded(&self.locales.iter().map(String::as_str).collect::<Vec<_>>()),
            debug: self.debug,
            flexlib: self.flexlib.as_ref().map(|p| shown(p)),
            load_config: self.load_config.iter().map(|p| shown(p)).collect(),
            check: self.check_only.then_some(true),
            ..CompcInvocation::default()
        }
    }

    /// flexlib / load-config / output / directory flags.
    fn push_head(&self, argv: &mut Vec<String>) {
        if let Some(flexlib) = &self.flexlib {
            argv.push(format!("--flexlib={}", shown(flexlib)));
        }
        push_paths(argv, "--load-config", &self.load_config);
        if let Some(output) = self.resolved_output() {
            match self.kind {
                TargetKind::Application => argv.push(format!("--output={}", shown(&output))),
                TargetKind::Library => argv.push(format!("-output={}", shown(&output))),
            }
        }
        if self.kind == TargetKind::Library && self.directory {
            argv.push("-directory=true".to_string());
        }
    }

    /// Path/list/define/bool flags shared by both pipelines.
    fn push_shared(&self, argv: &mut Vec<String>) {
        push_paths(argv, "--source-path", &self.source_path);
        push_paths(argv, "--compiler.library-path", &self.library_path);
        push_paths(
            argv,
            "--compiler.external-library-path",
            &self.external_library_path,
        );
        for locale in &self.locales {
            argv.push(format!("--locale={locale}"));
        }
        for define in &self.defines {
            argv.push(format!("--compiler.define={define}"));
        }
        push_bool(argv, "debug", self.debug);
        push_bool(argv, "optimize", self.optimize);
        push_bool(argv, "strict", self.strict);
        push_bool(argv, "warnings", self.warnings);
    }

    /// Library-only include flags.
    fn push_library(&self, argv: &mut Vec<String>) {
        if !self.include_classes.is_empty() {
            argv.push(format!(
                "-include-classes={}",
                self.include_classes.join(",")
            ));
        }
        push_paths(argv, "-include-sources", &self.include_sources);
        push_paths(
            argv,
            "--compiler.include-libraries",
            &self.include_libraries,
        );
    }
}

fn shown(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Comma-expand like compc's argv conversion (`push_list` pieces).
fn expanded(values: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for value in values {
        push_list(&mut out, value);
    }
    out
}

fn expanded_paths(paths: &[PathBuf]) -> Vec<String> {
    let shown_paths: Vec<String> = paths.iter().map(|p| shown(p)).collect();
    expanded(&shown_paths.iter().map(String::as_str).collect::<Vec<_>>())
}

fn push_paths(argv: &mut Vec<String>, flag: &str, paths: &[PathBuf]) {
    for path in paths {
        argv.push(format!("{flag}={}", shown(path)));
    }
}

fn push_bool(argv: &mut Vec<String>, flag: &str, value: Option<bool>) {
    if let Some(value) = value {
        argv.push(format!("--{flag}={value}"));
    }
}
