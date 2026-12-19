//! `digest-cli`: `bin/digest` equivalent — port of
//! `flex2.tools.DigestTool` (FLEX-36 slice 1).
//!
//! Given an RSL file and a SWC (or a directory holding SWCs),
//! recompute the SHA-256 of the RSL bytes and rewrite the SWC's
//! `catalog.xml` digest for `library.swf`. The observable
//! surface mirrors the Java tool exactly: `CommandLineConfigurator`
//! argument forms (compat/GNU/equals/append/`+token`/`--`),
//! defaults + commit validation, help/version handling, the
//! console-logger line formats, the silent-swallow error paths
//! (missing SWC, duplicate script names, exploded write
//! failures all exit 0), and the Ant-zip/Swc.save write tail in
//! `flex-swc`.
//!
//! Documented divergences (see `docs/workflow/small-tools.md`):
//! SAX-vs-quick-xml malformed-XML message shapes, Java-helpful
//! NPE texts are reproduced only for the two shapes the tool
//! reaches, and ZIP entry data sits under flex-swc's archive
//! size limits where the Java zip layer has none.

pub mod config;
pub mod help;

use std::io::Read as _;
use std::path::{Path, PathBuf};

use crate::digest::config::{Buffer, ConfigError, DigestConfig};
use crate::digest::help::{DIGEST_START_MESSAGE, HELP_START_MESSAGE, HELP_SUFFIX, VERSION_LINE};
use flex_swc::write::export::{ExportArchive, ExportError};
use flex_swc::{
    Digest, SwcArchive, compute_sha256_hex, is_newer_lib_version, parse_catalog_ordered,
    persist_export, render_export_catalog, set_library_digest,
};

const PROGRAM: &str = "digest";

/// Run the tool over `args` (without argv[0]); returns the exit
/// code (`ThreadLocalToolkit.errorCount()` in Java).
pub fn run(args: &[String], out: &mut dyn std::fmt::Write, err: &mut dyn std::fmt::Write) -> i32 {
    let mut buf = Buffer::with_defaults();
    if let Err(e) = buf.parse(args) {
        return config_error_exit(&e, out, err);
    }
    if buf.has_var("version") {
        let _ = write!(out, "{VERSION_LINE}");
        return 0;
    }
    if buf.has_var("help") {
        let keywords = help_keywords(&buf);
        // Mxmlc.processHelp: logInfo(start) + println() + println(usage).
        let _ = write!(out, "{HELP_START_MESSAGE}\n\n{}", help::usage(&keywords));
        let _ = writeln!(out);
        return 0;
    }
    let cfg = match buf.commit() {
        Ok(cfg) => cfg,
        Err(e) => return config_error_exit(&e, out, err),
    };
    run_body(&cfg, out, err)
}

fn config_error_exit(
    e: &ConfigError,
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> i32 {
    let _ = write!(out, "{DIGEST_START_MESSAGE}");
    let _ = writeln!(err, "{}", e.error_line());
    let _ = writeln!(err);
    if e.wants_help_suffix() {
        let _ = write!(err, "{HELP_SUFFIX}");
    }
    1
}

/// `Mxmlc.processHelp` keyword collection: dash-stripped help
/// values; the empty set becomes `{"help"}`.
fn help_keywords(buf: &Buffer) -> Vec<String> {
    let mut keywords: Vec<String> = Vec::new();
    for arg in buf.var_args("help") {
        let stripped = arg.trim_start_matches('-').to_string();
        if !keywords.contains(&stripped) {
            keywords.push(stripped);
        }
    }
    if keywords.is_empty() {
        keywords.push("help".to_string());
    }
    keywords
}

/// One loaded SWC from the group resolution.
struct LoadedSwc {
    /// Canonical location (the `OutputMessage` text).
    location: String,
    catalog: flex_swc::OrderedCatalog,
    archive: ExportArchive,
}

enum LoadFailure {
    /// `SwcException.SwcNotFound` — swallowed by the tool.
    Silent,
    /// SwcNotLoaded already formatted for stderr (exit 1).
    Logged(String),
}

fn run_body(
    cfg: &DigestConfig,
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> i32 {
    // Open the RSL stream first (DigestTool.java:105-106): a
    // FileNotFoundException lands in the Throwable catch.
    let opened = std::fs::File::open(&cfg.rsl_file);
    let mut library_input = match opened {
        Ok(f) => f,
        Err(e) => {
            let _ = writeln!(err, "Error: {} ({})", cfg.rsl_file, io_strerror(&e));
            let _ = writeln!(err);
            return 1;
        }
    };

    // SwcCache.getSwcGroup({swcPath}) — loads every resolved SWC.
    let group = match resolve_group(&cfg.swc_path) {
        Ok(group) => group,
        Err(LoadFailure::Silent) => return 0,
        Err(LoadFailure::Logged(line)) => {
            let _ = writeln!(err, "{line}");
            let _ = writeln!(err);
            return 1;
        }
    };
    let mut loaded: Vec<LoadedSwc> = Vec::new();
    for target in &group {
        match load_swc(target, err) {
            Ok(swc) => loaded.push(swc),
            Err(LoadFailure::Silent) => return 0,
            Err(LoadFailure::Logged(line)) => {
                let _ = writeln!(err, "{line}");
                let _ = writeln!(err);
                return 1;
            }
        }
    }

    // FileTooBig check (DigestTool.java:112-118) precedes the
    // group-size check and the read.
    let file_len = std::fs::metadata(&cfg.rsl_file).map_or(0, |m| m.len());
    if file_len > 2_147_483_647 {
        let absolute = absolute_path(&cfg.rsl_file);
        let e = ConfigError {
            source: None,
            message: format!(
                "'{absolute}' is too big to be processed. The maximum file size is 2 GB. "
            ),
        };
        return config_error_exit(&e, out, err);
    }
    let mut file_bytes = Vec::new();
    if let Err(e) = library_input.read_to_end(&mut file_bytes) {
        // Java read() faults surface through the Throwable catch;
        // the message is the IOException text.
        let _ = writeln!(err, "Error: {}", io_strerror(&e));
        let _ = writeln!(err);
        return 1;
    }
    let digest = Digest {
        digest_type: Digest::SHA_256.to_string(),
        signed: cfg.signed,
        value: compute_sha256_hex(&file_bytes),
    };

    // group.getSwcs().values().toArray(new Swc[1]) quirks.
    if loaded.len() > 1 {
        let _ = writeln!(err, "Error: expecting one swc file, found {}", loaded.len());
        let _ = writeln!(err);
        return 1;
    }
    if loaded.is_empty() {
        let _ = writeln!(
            err,
            "Error: Cannot invoke \"flex2.compiler.swc.Swc.setDigest(String, flex2.compiler.swc.Digest)\" because \"swc\" is null"
        );
        let _ = writeln!(err);
        return 1;
    }
    let swc = &mut loaded[0];
    set_library_digest(&mut swc.catalog, &digest);

    let (files, archive_count) = swc.archive.writer_files();
    // ScriptUsedMultipleTimes: SwcException swallowed whole.
    let Ok(rendered) = render_export_catalog(&swc.catalog, &files, archive_count) else {
        return 0;
    };
    match persist_export(
        Path::new(&swc.location),
        &swc.archive,
        rendered.as_bytes(),
        &files,
    ) {
        Ok(()) => {
            let _ = writeln!(out, "Digest information was updated in {}", swc.location);
            0
        }
        Err(ExportError::ZipSaveFailed(trace)) => {
            // The archive save printed its one-line diagnostic and
            // swallowed the fault; the tool still reports success.
            let _ = write!(err, "{trace}");
            let _ = writeln!(out, "Digest information was updated in {}", swc.location);
            0
        }
        Err(ExportError::FileNotWritten { .. } | ExportError::ScriptUsedMultipleTimes(_)) => 0,
    }
}

/// Group resolution targets in `getSwcs` order.
struct Target {
    path: PathBuf,
    kind: TargetKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TargetKind {
    Zip,
    Exploded,
}

/// `SwcCache.getSwcs(String)` (SwcCache.java:180-228): missing
/// path throws `SwcNotFound` (silent); a file or a directory
/// holding `catalog.xml` is a single SWC; other directories
/// scan one level for `*.swc` (case-insensitive suffix, skipping
/// `*-generated.swc`).
fn resolve_group(swc_path: &str) -> Result<Vec<Target>, LoadFailure> {
    let path = Path::new(swc_path);
    if !path.exists() {
        return Err(LoadFailure::Silent);
    }
    let catalog_inside = path.join(flex_swc::CATALOG_XML);
    if !path.is_dir() || catalog_inside.exists() {
        let kind = if path.is_dir() {
            TargetKind::Exploded
        } else {
            TargetKind::Zip
        };
        return Ok(vec![Target {
            path: path.to_path_buf(),
            kind,
        }]);
    }
    let mut targets = Vec::new();
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            let candidate = entry.path();
            if candidate.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_lowercase();
            #[expect(
                clippy::case_sensitive_file_extension_comparisons,
                reason = "mirrors Java lowercase-name endsWith checks (SwcCache.java:216-219); name is already lowercased"
            )]
            if name.ends_with("-generated.swc") || !name.ends_with(".swc") {
                continue;
            }
            // Java includes only canRead() files in the group.
            if std::fs::File::open(&candidate).is_err() {
                continue;
            }
            targets.push(Target {
                path: candidate,
                kind: TargetKind::Zip,
            });
        }
    }
    Ok(targets)
}

/// `SwcCache.getSwc`: canonicalize, open the archive, read the
/// catalog. Failures become `SwcNotLoaded` (logged, exit 1).
fn load_swc(target: &Target, err: &mut dyn std::fmt::Write) -> Result<LoadedSwc, LoadFailure> {
    let canonical = std::fs::canonicalize(&target.path).unwrap_or_else(|_| target.path.clone());
    let location = canonical.to_string_lossy().into_owned();
    let base_name = target.path.file_name().map_or_else(
        || target.path.to_string_lossy().into_owned(),
        |n| n.to_string_lossy().into_owned(),
    );
    let not_loaded = |cause: String| {
        LoadFailure::Logged(format!("Error: unable to load SWC {base_name}: {cause}"))
    };

    let (catalog_text, archive) = match target.kind {
        TargetKind::Zip => {
            let opened = SwcArchive::open(&canonical).map_err(|e| not_loaded(e.to_string()))?;
            let text = catalog_text_of(&opened).map_err(not_loaded)?;
            let text = String::from_utf8(text)
                .map_err(|e| not_loaded(flex_swc::ArchiveError::CatalogNotUtf8(e).to_string()))?;
            (text, ExportArchive::from_archive(&opened))
        }
        TargetKind::Exploded => {
            let catalog_path = canonical.join(flex_swc::CATALOG_XML);
            let bytes = std::fs::read(&catalog_path).map_err(|e| {
                not_loaded(format!(
                    "{} ({})",
                    catalog_path.to_string_lossy(),
                    io_strerror(&e)
                ))
            })?;
            let text = String::from_utf8(bytes).map_err(|e| not_loaded(e.to_string()))?;
            (text, ExportArchive::from_exploded(&canonical))
        }
    };

    let catalog = parse_catalog_ordered(&catalog_text).map_err(|e| not_loaded(e.to_string()))?;
    // Swc.read OldVersion warning (Swc.java:507-518): warning
    // only — the exit code stays 0.
    if let Some(lib) = &catalog.versions.lib_version
        && is_newer_lib_version(Some(lib))
    {
        let _ = writeln!(
            err,
            "Warning: {location} version {lib} is incompatible with compiler version 1.2."
        );
        let _ = writeln!(err);
    }
    Ok(LoadedSwc {
        location,
        catalog,
        archive,
    })
}

fn catalog_text_of(archive: &SwcArchive) -> Result<Vec<u8>, String> {
    archive
        .catalog_bytes()
        .map(<[u8]>::to_vec)
        .ok_or_else(|| flex_swc::ArchiveError::CatalogMissing.to_string())
}

/// `File.getAbsolutePath` shape: cwd-joined when relative (no
/// symlink resolution; dot segments normalized by the OS path
/// join rules Java applies for the common cases).
#[must_use]
pub fn absolute_path(path: &str) -> String {
    let p = Path::new(path);
    if p.is_absolute() {
        return path.to_string();
    }
    match std::env::current_dir() {
        Ok(cwd) => cwd.join(p).to_string_lossy().into_owned(),
        Err(_) => path.to_string(),
    }
}

/// OS strerror text without Rust's ` (os error N)` suffix.
#[must_use]
pub fn io_strerror(err: &std::io::Error) -> String {
    let text = err.to_string();
    match text.rfind(" (os error ") {
        Some(idx) => text[..idx].to_string(),
        None => text,
    }
}

/// Program name used in the help suffix (the Java `PROGRAM_NAME`).
#[must_use]
pub const fn program_name() -> &'static str {
    PROGRAM
}
