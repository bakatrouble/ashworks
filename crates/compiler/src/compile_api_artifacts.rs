//! In-memory artifact capture for the typed entry: the
//! driver seam between the pipelines' emit tails
//! and `compile_typed` (see `compile_api.rs`).

use std::path::{Path, PathBuf};

use crate::compc::args::CompcInvocation;
use crate::compile_api::{Artifact, ArtifactKind, CompileConfig};
use crate::mxmlc::cli::arg_defs::mxmlc_arg_defs::MxmlcArgs;

/// In-memory capture for primary compile outputs: `Mutex`-guarded
/// because multi-target runs emit from pool workers; capture
/// order is completion order and the collector reorders to spec
/// order. `None` sink at a write site = legacy disk write (argv
/// entries, watch mode). Explicit-path side files (link-report,
/// resource bundles, diagnostics output) are not artifacts and
/// stay on disk.
pub(crate) struct ArtifactSink {
    captured: std::sync::Mutex<Vec<Artifact>>,
}

impl ArtifactSink {
    pub(crate) fn new() -> Self {
        Self {
            captured: std::sync::Mutex::new(Vec::new()),
        }
    }

    /// Record one primary output instead of writing it.
    pub(crate) fn record(&self, path: PathBuf, bytes: Vec<u8>, kind: ArtifactKind) {
        if let Ok(mut guard) = self.captured.lock() {
            guard.push(Artifact {
                path: Some(path),
                bytes,
                kind,
            });
        }
    }

    /// Take every captured artifact (compile finished; late
    /// writes would be dropped).
    pub(crate) fn take_captured(&self) -> Vec<Artifact> {
        self.captured
            .lock()
            .map_or_else(|_| Vec::new(), |mut guard| std::mem::take(&mut *guard))
    }
}

/// Write one primary output through the sink seam: captured when
/// `sink` is `Some` (typed entry), written to disk otherwise
/// (legacy argv/watch entries). Disk errors surface as `io::Error`
/// so call sites keep their existing messages and exit codes.
pub(crate) fn write_primary(
    sink: Option<&ArtifactSink>,
    path: &Path,
    bytes: &[u8],
    kind: ArtifactKind,
) -> std::io::Result<()> {
    match sink {
        Some(sink) => {
            sink.record(path.to_path_buf(), bytes.to_vec(), kind);
            Ok(())
        }
        None => std::fs::write(path, bytes),
    }
}

/// Order sink-captured artifacts into the result shape: primary
/// outputs in spec order (matched by recorded path, falling back
/// to capture position within the kind), then dump-config. The
/// first primary missing on success is the same
/// `OUTPUT_UNREADABLE` failure as the disk read-back rule.
pub(crate) fn collect_artifacts_memory(
    config: &CompileConfig,
    captured: &[Artifact],
    check_only: bool,
) -> Result<Vec<Artifact>, (String, Option<PathBuf>)> {
    let by_kind = |kind: ArtifactKind| -> Vec<&Artifact> {
        captured.iter().filter(|a| a.kind == kind).collect()
    };
    match config {
        CompileConfig::Application(args) => {
            let mut artifacts = Vec::new();
            let swfs = by_kind(ArtifactKind::Swf);
            for (index, path) in app_primary_paths(args).into_iter().enumerate() {
                if check_only {
                    artifacts.push(Artifact {
                        path: Some(path),
                        bytes: Vec::new(),
                        kind: ArtifactKind::Swf,
                    });
                    continue;
                }
                let found = swfs
                    .iter()
                    .find(|artifact| artifact.path.as_deref() == Some(path.as_path()))
                    .or_else(|| swfs.get(index));
                match found {
                    Some(artifact) => artifacts.push((*artifact).clone()),
                    None => {
                        if index == 0 {
                            return Err((
                                format!("cannot read output '{}': not emitted", path.display()),
                                Some(path),
                            ));
                        }
                    }
                }
            }
            if let Some(dump) = by_kind(ArtifactKind::DumpConfig).into_iter().next() {
                artifacts.push(dump.clone());
            }
            Ok(artifacts)
        }
        CompileConfig::Library(args) => {
            let Some((path, kind)) = lib_primary(args) else {
                return Ok(Vec::new());
            };
            if check_only {
                return Ok(vec![Artifact {
                    path: Some(path),
                    bytes: Vec::new(),
                    kind,
                }]);
            }
            let found = captured
                .iter()
                .find(|a| a.kind == kind && a.path.as_deref() == Some(path.as_path()))
                .or_else(|| captured.iter().find(|a| a.kind == kind));
            match found {
                Some(artifact) => {
                    // Directory outputs ride along after the
                    // primary payload (catalog + extras, capture
                    // order); a non-directory capture has none.
                    let mut out = vec![artifact.clone()];
                    out.extend(captured.iter().filter(|a| a.kind != kind).cloned());
                    Ok(out)
                }
                None => Err((
                    format!("cannot read output '{}': not emitted", path.display()),
                    Some(path),
                )),
            }
        }
    }
}

/// Application output paths: per-target specs (`source[=output]`),
/// else the shared `output` field, else derived `<main>.swf`.
pub(crate) fn app_primary_paths(args: &MxmlcArgs) -> Vec<PathBuf> {
    if !args.output_extras.target.is_empty() {
        return args
            .output_extras
            .target
            .iter()
            .map(|spec| match spec.split_once('=') {
                Some((_, out)) => PathBuf::from(out),
                None => Path::new(spec).with_extension("swf"),
            })
            .collect();
    }
    if let Some(out) = &args.output.output {
        return vec![PathBuf::from(out)];
    }
    args.file_specs
        .first()
        .map(|spec| Path::new(spec).with_extension("swf"))
        .into_iter()
        .collect()
}

/// Optional progress-sink slot on a
/// `CompileRequest`: the wrapper keeps the request
/// `Default`/`Debug`/`Clone` (a bare `Arc<dyn>` is
/// none of those) while attaching stays a plain
/// assignment at the CLI.
#[derive(Clone, Default)]
pub struct ProgressSink(Option<std::sync::Arc<dyn ash_driver::BuildProgressSink>>);

impl ProgressSink {
    /// Attach `sink` (reporting on).
    #[must_use]
    pub fn new(sink: std::sync::Arc<dyn ash_driver::BuildProgressSink>) -> Self {
        Self(Some(sink))
    }

    /// The attached sink, if any.
    #[must_use]
    pub fn as_option(&self) -> Option<&std::sync::Arc<dyn ash_driver::BuildProgressSink>> {
        self.0.as_ref()
    }

    /// Whether a sink is attached.
    #[must_use]
    pub fn is_attached(&self) -> bool {
        self.0.is_some()
    }
}

impl std::fmt::Debug for ProgressSink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ProgressSink")
            .field(&self.0.is_some())
            .finish()
    }
}

/// Read back the outputs a successful run wrote. The first
/// primary artifact must be readable (the facade's
/// `OUTPUT_UNREADABLE` rule); later multi-target entries that
/// vanished are skipped rather than failing the compile.
pub(crate) fn collect_artifacts(
    config: &CompileConfig,
    check_only: bool,
) -> Result<Vec<Artifact>, (String, Option<PathBuf>)> {
    match config {
        CompileConfig::Application(args) => {
            let mut artifacts = Vec::new();
            for (index, path) in app_primary_paths(args).into_iter().enumerate() {
                if check_only {
                    artifacts.push(Artifact {
                        path: Some(path),
                        bytes: Vec::new(),
                        kind: ArtifactKind::Swf,
                    });
                    continue;
                }
                match crate::compile::read_output_bytes(&path) {
                    Ok(bytes) => artifacts.push(Artifact {
                        path: Some(path),
                        bytes,
                        kind: ArtifactKind::Swf,
                    }),
                    Err(message) => {
                        if index == 0 {
                            return Err((message, Some(path)));
                        }
                    }
                }
            }
            if let Some(dump) = &args.output_extras.dump_config
                && let Ok(bytes) = std::fs::read(dump)
            {
                artifacts.push(Artifact {
                    path: Some(dump.clone()),
                    bytes,
                    kind: ArtifactKind::DumpConfig,
                });
            }
            Ok(artifacts)
        }
        CompileConfig::Library(args) => {
            let Some((path, kind)) = lib_primary(args) else {
                return Ok(Vec::new());
            };
            if check_only {
                return Ok(vec![Artifact {
                    path: Some(path),
                    bytes: Vec::new(),
                    kind,
                }]);
            }
            match crate::compile::read_output_bytes(&path) {
                Ok(bytes) => Ok(vec![Artifact {
                    path: Some(path),
                    bytes,
                    kind,
                }]),
                Err(message) => Err((message, Some(path))),
            }
        }
    }
}

/// Library primary output (`library.swf` payload in directory mode).
pub(crate) fn lib_primary(args: &CompcInvocation) -> Option<(PathBuf, ArtifactKind)> {
    let out = args.output.as_deref()?;
    if args.directory {
        Some((Path::new(out).join("library.swf"), ArtifactKind::LibrarySwf))
    } else {
        Some((PathBuf::from(out), ArtifactKind::Swc))
    }
}
