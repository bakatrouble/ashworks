//! Per-invocation shared immutable loads for multi-target mode
//! (extracted from [`super::multi_target`] for the layout cap):
//! config extras, namespace manifests, theme resolution, flexlib
//! property bundles, the assembled SWC side (template + per-target
//! replay), and link-side framework inputs (`Arc`-shared). Stage-time
//! entry points [`swc_side_for`]/[`framework_inputs_for`] hide the
//! shared-vs-legacy split from `stage`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, MutexGuard};

use ash_config::compat::CompatError;
use ash_resolve::{NamespaceManifests, ReportedRecord, SwcLibpath, SymbolTable};

use super::driver_typed::DiagnosticCollector;
use super::framework::FrameworkInputs;
use crate::mxmlc::staging::ExtraConfig;
use crate::mxmlc::staging::swc_side::PARTIAL_EXTERNS;
use crate::mxmlc::staging::swc_side::SwcSide;
use crate::mxmlc::staging::swc_side::load_swc_side;

/// Outcome of building the SWC side once per invocation. Diagnostics
/// are captured verbatim and replayed per target so each target's
/// stderr matches a separate invocation byte for byte.
pub(crate) enum SwcSideTemplate {
    Ready(Box<ReadyTemplate>),
    /// Load-phase failure (`SwcNotLoaded`): no output file is written.
    LoadFailed {
        diagnostics: String,
        records: Vec<ReportedRecord>,
        code: ExitCode,
    },
    /// Partial-externs gate: each target still gets its (empty) output
    /// file, at its own output path.
    PartialExterns {
        diagnostics: String,
        records: Vec<ReportedRecord>,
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
    pub(crate) seed_pairs: Vec<(ash_ids::QName, ash_ids::Symbol)>,
    pub(crate) diagnostics: String,
    pub(crate) records: Vec<ReportedRecord>,
}

/// Per-invocation cache of immutable loads shared across targets.
/// Lives for exactly one `cli::run` multi-target invocation; every
/// entry is keyed implicitly by the invocation's (single) args/config,
/// never by fixture or file names. All per-target mutable state
/// (symbol tables, staged roots, generated dirs) stays outside.
#[derive(Default)]
pub(crate) struct SharedLoads {
    extra: Option<ExtraConfig>,
    manifests: Option<(NamespaceManifests, Vec<CompatError>)>,
    themes: Option<(Vec<PathBuf>, Vec<String>)>,
    flexlib_properties: Option<Vec<PathBuf>>,
    swc_side: Option<SwcSideTemplate>,
    framework: Option<FrameworkSlot>,
}

/// One cached framework-inputs build: lookup key plus shared value.
type FrameworkSlot = (Vec<PathBuf>, Vec<PathBuf>, Option<Arc<FrameworkInputs>>);

/// Lock the per-invocation shared loads. Poisoned locks recover the
/// inner value (the cache holds only immutable loads; a poisoned
/// lock means a build closure panicked, and reusing the partial
/// cache matches the former `RefCell` serial behavior of simply
/// continuing on the same thread).
pub(crate) fn lock_shared(shared: &Mutex<SharedLoads>) -> MutexGuard<'_, SharedLoads> {
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

// `FrameworkInputs`/`SharedLoads` are shared across targets by
// `Arc`/`Mutex` (follow-up item 6): keep them
// `Send + Sync` so a future parallel multi-target loop can hand a
// `CompileRequest` (which borrows `&Mutex<SharedLoads>`) to worker
// threads. Compile-time checked; a new non-`Sync` field fails here.
const _: fn() = || {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<FrameworkInputs>();
    assert_send_sync::<SharedLoads>();
};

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
        build: impl FnOnce() -> (NamespaceManifests, Vec<CompatError>),
    ) -> (NamespaceManifests, Vec<CompatError>) {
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
    /// built once and shared by `Arc` afterwards (the context's
    /// interior index cache is a pure memo, safe to share).
    pub(crate) fn framework_inputs(
        &mut self,
        extras: &[PathBuf],
        externs: &[PathBuf],
        build: impl FnOnce() -> Option<FrameworkInputs>,
    ) -> Option<Arc<FrameworkInputs>> {
        if let Some((key_extras, key_externs, cached)) = &self.framework
            && key_extras == extras
            && key_externs == externs
        {
            return cached.clone();
        }
        let computed = build().map(Arc::new);
        self.framework = Some((extras.to_vec(), externs.to_vec(), computed.clone()));
        computed
    }

    /// Assemble the SWC side on first use (capturing its diagnostics
    /// and seed symbols), then replay/clone it for every target.
    /// `output_path` is this target's derived output, used only for
    /// the partial-externs empty-file side effect; `None` suppresses
    /// it (typed in-memory compiles write nothing on this path).
    pub(crate) fn swc_side(
        &mut self,
        build: impl FnOnce(
            &mut SymbolTable,
            &mut String,
            &DiagnosticCollector,
        ) -> Result<SwcSide, ExitCode>,
        symbols: &mut SymbolTable,
        stderr: &mut dyn std::fmt::Write,
        records: Option<&DiagnosticCollector>,
        output_path: Option<&str>,
    ) -> Result<SwcSide, ExitCode> {
        if self.swc_side.is_none() {
            let mut scratch = SymbolTable::default();
            let mut diagnostics = String::new();
            let built_records = DiagnosticCollector::new();
            let template = match build(&mut scratch, &mut diagnostics, &built_records) {
                Ok((libpath, link_libraries, link_externs)) => {
                    SwcSideTemplate::Ready(Box::new(ReadyTemplate {
                        libpath,
                        link_libraries,
                        link_externs,
                        seed_pairs: scratch
                            .definitions()
                            .iter()
                            .map(|(q, s)| (*q, *s))
                            .collect(),
                        diagnostics,
                        records: built_records.take(),
                    }))
                }
                Err(code) if code == ExitCode::from(PARTIAL_EXTERNS) => {
                    SwcSideTemplate::PartialExterns {
                        diagnostics,
                        records: built_records.take(),
                    }
                }
                Err(code) => SwcSideTemplate::LoadFailed {
                    diagnostics,
                    records: built_records.take(),
                    code,
                },
            };
            self.swc_side = Some(template);
        }
        // `None` here is unreachable (just built above); replay
        // defensively as exit 1 rather than panicking.
        match self.swc_side.as_ref() {
            Some(SwcSideTemplate::Ready(ready)) => {
                let _ = write!(stderr, "{}", ready.diagnostics);
                if let Some(collector) = records {
                    collector.extend(ready.records.clone());
                }
                for (def, owner) in &ready.seed_pairs {
                    symbols.define(def, owner.as_str());
                }
                Ok((
                    ready.libpath.clone(),
                    ready.link_libraries.clone(),
                    ready.link_externs.clone(),
                ))
            }
            Some(SwcSideTemplate::LoadFailed {
                diagnostics,
                records: template_records,
                code,
            }) => {
                let _ = write!(stderr, "{diagnostics}");
                if let Some(collector) = records {
                    collector.extend(template_records.clone());
                }
                Err(*code)
            }
            Some(SwcSideTemplate::PartialExterns {
                diagnostics,
                records: template_records,
            }) => {
                let _ = write!(stderr, "{diagnostics}");
                if let Some(collector) = records {
                    collector.extend(template_records.clone());
                }
                if let Some(path) = output_path {
                    let _ = std::fs::write(path, []);
                }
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
            let side_path = (request.sink.is_none()).then_some(output_path.as_str());
            lock_shared(shared).swc_side(
                |scratch, buf, collector| {
                    load_swc_side(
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
                        Some(collector),
                    )
                },
                symbols,
                stderr,
                request.records,
                side_path,
            )
        }
        None => match load_swc_side(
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
            request.records,
        ) {
            Err(code) if code == ExitCode::from(PARTIAL_EXTERNS) => {
                if request.sink.is_none() {
                    let _ = std::fs::write(super::compile::derived_output(request), []);
                }
                Err(ExitCode::from(1))
            }
            result => result,
        },
    }
}

/// Stage-time link-side framework inputs for one target: the shared
/// `Arc` in multi-target mode, a fresh load in legacy mode.
pub(crate) fn framework_inputs_for(
    request: &super::compile::CompileRequest<'_>,
    link_extras: &[PathBuf],
    extern_paths: &[PathBuf],
) -> Option<Arc<FrameworkInputs>> {
    match &request.shared {
        Some(shared) => lock_shared(shared).framework_inputs(link_extras, extern_paths, || {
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
        .map(Arc::new),
    }
}
