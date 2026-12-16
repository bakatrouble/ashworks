//! Per-invocation shared immutable loads for multi-target mode
//! (extracted from [`super::multi_target`] for the layout cap):
//! config extras, namespace manifests, theme resolution, flexlib
//! property bundles, the assembled SWC side (template + per-target
//! replay), and link-side framework inputs (`Rc`-shared). Stage-time
//! entry points [`swc_side_for`]/[`framework_inputs_for`] hide the
//! shared-vs-legacy split from `stage`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use flex_compiler_core::{NamespaceManifests, SwcLibpath, SymbolTable};

use super::framework::FrameworkInputs;
use crate::staging::ExtraConfig;
use crate::staging::swc_side::SwcSide;

/// Outcome of building the SWC side once per invocation. Diagnostics
/// are captured verbatim and replayed per target so each target's
/// stderr matches a separate invocation byte for byte.
pub(crate) enum SwcSideTemplate {
    Ready(Box<ReadyTemplate>),
    /// Load-phase failure (`SwcNotLoaded`): no output file is written.
    LoadFailed {
        diagnostics: String,
        code: ExitCode,
    },
    /// Partial-externs gate: each target still gets its (empty) output
    /// file, at its own output path.
    PartialExterns {
        diagnostics: String,
    },
}

/// Successful SWC-side build, boxed inside [`SwcSideTemplate::Ready`]
/// so the failure variants stay small.
pub(crate) struct ReadyTemplate {
    pub(crate) libpath: Option<SwcLibpath>,
    pub(crate) link_libraries: Vec<PathBuf>,
    pub(crate) link_externs: Vec<PathBuf>,
    /// `(def, owner)` pairs the original seeding passes produced
    /// (first-wins table: replay order does not matter).
    pub(crate) seed_pairs: Vec<(String, String)>,
    pub(crate) diagnostics: String,
}

/// Per-invocation cache of immutable loads shared across targets.
/// Lives for exactly one `cli::run` multi-target invocation; every
/// entry is keyed implicitly by the invocation's (single) args/config,
/// never by fixture or file names. All per-target mutable state
/// (symbol tables, staged roots, generated dirs) stays outside.
#[derive(Default)]
pub(crate) struct SharedLoads {
    extra: Option<ExtraConfig>,
    manifests: Option<(NamespaceManifests, Vec<String>)>,
    themes: Option<(Vec<PathBuf>, Vec<String>)>,
    flexlib_properties: Option<Vec<PathBuf>>,
    swc_side: Option<SwcSideTemplate>,
    framework: Option<FrameworkSlot>,
}

/// One cached framework-inputs build: lookup key plus shared value.
type FrameworkSlot = (Vec<PathBuf>, Vec<PathBuf>, Option<Rc<FrameworkInputs>>);

impl SharedLoads {
    pub(crate) fn extra_config(&mut self, build: impl FnOnce() -> ExtraConfig) -> ExtraConfig {
        if let Some(extra) = &self.extra {
            return extra.clone();
        }
        let extra = build();
        self.extra = Some(extra.clone());
        extra
    }

    pub(crate) fn manifests(
        &mut self,
        build: impl FnOnce() -> (NamespaceManifests, Vec<String>),
    ) -> (NamespaceManifests, Vec<String>) {
        if let Some(cached) = &self.manifests {
            return cached.clone();
        }
        let computed = build();
        self.manifests = Some(computed.clone());
        computed
    }

    pub(crate) fn themes(
        &mut self,
        build: impl FnOnce() -> (Vec<PathBuf>, Vec<String>),
    ) -> (Vec<PathBuf>, Vec<String>) {
        if let Some(cached) = &self.themes {
            return cached.clone();
        }
        let computed = build();
        self.themes = Some(computed.clone());
        computed
    }

    pub(crate) fn flexlib_properties(
        &mut self,
        build: impl FnOnce() -> Vec<PathBuf>,
    ) -> Vec<PathBuf> {
        if let Some(cached) = &self.flexlib_properties {
            return cached.clone();
        }
        let computed = build();
        self.flexlib_properties = Some(computed.clone());
        computed
    }

    /// Link-side framework inputs for one `(extras, externs)` key,
    /// built once and shared by `Rc` afterwards (the context's
    /// interior index cache is a pure memo, safe to share).
    pub(crate) fn framework_inputs(
        &mut self,
        extras: &[PathBuf],
        externs: &[PathBuf],
        build: impl FnOnce() -> Option<FrameworkInputs>,
    ) -> Option<Rc<FrameworkInputs>> {
        if let Some((key_extras, key_externs, cached)) = &self.framework
            && key_extras == extras
            && key_externs == externs
        {
            return cached.clone();
        }
        let computed = build().map(Rc::new);
        self.framework = Some((extras.to_vec(), externs.to_vec(), computed.clone()));
        computed
    }

    /// Assemble the SWC side on first use (capturing its diagnostics
    /// and seed symbols), then replay/clone it for every target.
    /// `output_path` is this target's derived output, used only for
    /// the partial-externs empty-file side effect.
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors load_swc_side threading; grouping would churn the single call site"
    )]
    pub(crate) fn swc_side(
        &mut self,
        build: impl FnOnce(&mut SymbolTable, &mut String) -> Result<SwcSide, ExitCode>,
        symbols: &mut SymbolTable,
        stderr: &mut dyn std::fmt::Write,
        output_path: &str,
    ) -> Result<SwcSide, ExitCode> {
        if self.swc_side.is_none() {
            let mut scratch = SymbolTable::default();
            let mut diagnostics = String::new();
            let template = match build(&mut scratch, &mut diagnostics) {
                Ok((libpath, link_libraries, link_externs)) => {
                    SwcSideTemplate::Ready(Box::new(ReadyTemplate {
                        libpath,
                        link_libraries,
                        link_externs,
                        seed_pairs: scratch.definitions.into_iter().collect(),
                        diagnostics,
                    }))
                }
                Err(code) if code == ExitCode::from(crate::staging::swc_side::PARTIAL_EXTERNS) => {
                    SwcSideTemplate::PartialExterns { diagnostics }
                }
                Err(code) => SwcSideTemplate::LoadFailed { diagnostics, code },
            };
            self.swc_side = Some(template);
        }
        // `None` here is unreachable (just built above); replay
        // defensively as exit 1 rather than panicking.
        match self.swc_side.as_ref() {
            Some(SwcSideTemplate::Ready(ready)) => {
                let _ = write!(stderr, "{}", ready.diagnostics);
                for (def, owner) in &ready.seed_pairs {
                    symbols.define(def, owner);
                }
                Ok((
                    ready.libpath.clone(),
                    ready.link_libraries.clone(),
                    ready.link_externs.clone(),
                ))
            }
            Some(SwcSideTemplate::LoadFailed { diagnostics, code }) => {
                let _ = write!(stderr, "{diagnostics}");
                Err(*code)
            }
            Some(SwcSideTemplate::PartialExterns { diagnostics }) => {
                let _ = write!(stderr, "{diagnostics}");
                let _ = std::fs::write(output_path, []);
                Err(ExitCode::from(1))
            }
            None => Err(ExitCode::from(1)),
        }
    }
}

/// Stage-time SWC side for one target: shared template replay in
/// multi-target mode, direct load in legacy mode. The
/// partial-externs empty-output write stays per-target at this
/// target's derived output (reference creates it before linking).
pub(crate) fn swc_side_for(
    request: &super::compile::CompileRequest<'_>,
    extra: &ExtraConfig,
    locales: &[String],
    theme_swcs: Vec<PathBuf>,
    symbols: &mut SymbolTable,
    stderr: &mut dyn std::fmt::Write,
) -> Result<SwcSide, ExitCode> {
    let target = request.target;
    let tokens = request.tokens;
    let args = request.args;
    let config = request.config;
    let config_texts = request.config_texts;
    match &request.shared {
        Some(shared) => {
            let output_path = super::compile::derived_output(request);
            shared.borrow_mut().swc_side(
                |scratch, buf| {
                    crate::staging::swc_side::load_swc_side(
                        target,
                        tokens,
                        args,
                        config,
                        extra,
                        config_texts,
                        locales,
                        theme_swcs.clone(),
                        scratch,
                        buf,
                    )
                },
                symbols,
                stderr,
                &output_path,
            )
        }
        None => match crate::staging::swc_side::load_swc_side(
            target,
            tokens,
            args,
            config,
            extra,
            config_texts,
            locales,
            theme_swcs,
            symbols,
            stderr,
        ) {
            Err(code) if code == ExitCode::from(crate::staging::swc_side::PARTIAL_EXTERNS) => {
                let _ = std::fs::write(super::compile::derived_output(request), []);
                Err(ExitCode::from(1))
            }
            result => result,
        },
    }
}

/// Stage-time link-side framework inputs for one target: the shared
/// `Rc` in multi-target mode, a fresh load in legacy mode.
pub(crate) fn framework_inputs_for(
    request: &super::compile::CompileRequest<'_>,
    link_extras: &[PathBuf],
    extern_paths: &[PathBuf],
) -> Option<Rc<FrameworkInputs>> {
    match &request.shared {
        Some(shared) => shared
            .borrow_mut()
            .framework_inputs(link_extras, extern_paths, || {
                super::framework::load_framework_inputs(
                    request.tokens,
                    link_extras,
                    extern_paths,
                    request.args.effective_jobs(),
                )
            }),
        None => super::framework::load_framework_inputs(
            request.tokens,
            link_extras,
            extern_paths,
            request.args.effective_jobs(),
        )
        .map(Rc::new),
    }
}
