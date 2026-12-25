//! `SourcePath` classpath-overlap warnings (`SourcePath.java:290-340`,
//! display at `:601-605`, message `SourcePathBase.ClasspathOverlap`
//! in `compiler_en.properties:432`).
//!
//! `addPathElements` (`:290-323`), called once per batch of
//! directories, records at most one warning per call (`badPaths`
//! latch, `:300`): the first new directory for which
//! `FileUtil.isSubdirectoryOf` (`FileUtil.java:521-536`) matches an
//! already-accepted directory (either-direction prefix, parents
//! differing) and `checkValidPackageName` (`:325-340`) accepts the
//! longer-minus-shorter remainder as package segments. Only
//! existing directories participate (`f.isDirectory()`, `:297`);
//! when `allowSourcePathOverlap` is set nothing is collected
//! (`:300`). Collected warnings never block compilation — the
//! directory is added regardless (`:319`).
//!
//! Input forms: Java compares raw `pathFile.toString()` against
//! canonical existing dirs because expanded class-path names are
//! already absolute when they reach `addPathElements`. Port
//! entries may be verbatim relative config strings, so both sides
//! use the canonical absolute form (the shape Java's expanded
//! names already have), matching the former mxmlc staging
//! computation this replaces.

use std::path::Path;

use super::sourcepath::{canonical_or_absolute, is_subdirectory_of_index};
use crate::{ReportedCode, ReportedRecord, ReportedSeverity, SourcePath};

/// `SourcePath.ClasspathOverlap` (`SourcePath.java:611-622`):
/// `cpath` is the overlapping (new) entry, `directory` the
/// already-accepted entry it overlaps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClasspathOverlap {
    pub cpath: String,
    pub directory: String,
}

impl ClasspathOverlap {
    /// Typed record for this overlap warning (the log line renders
    /// from it).
    #[must_use]
    pub fn reported_record(&self) -> ReportedRecord {
        ReportedRecord {
            file: None,
            line: None,
            column: None,
            severity: ReportedSeverity::Warning,
            message: format!(
                "Source path entry, '{}', is a subdirectory of source path entry, '{}'.",
                self.cpath, self.directory
            ),
            code: Some(ReportedCode::Config.as_str().to_string()),
            found: None,
            label: None,
            byte_span: None,
        }
    }

    /// Java log line shape (`{level}: {message}`, message from
    /// `SourcePathBase.ClasspathOverlap` template,
    /// `compiler_en.properties:432`), rendered from the typed record.
    #[must_use]
    pub fn display_line(&self) -> String {
        let record = self.reported_record();
        format!("Warning: {}", record.message)
    }
}

/// AS3 reserved words (`StandardDefs.as3ReservedWords`,
/// `flex2/compiler/mxml/lang/StandardDefs.java:627-682`), rejected
/// as package segments by `TextParser.isValidIdentifier`.
const AS3_RESERVED_WORDS: &[&str] = &[
    "as",
    "break",
    "case",
    "catch",
    "class",
    "continue",
    "default",
    "do",
    "else",
    "extends",
    "false",
    "final",
    "finally",
    "for",
    "function",
    "goto",
    "if",
    "implements",
    "import",
    "in",
    "include",
    "instanceof",
    "interface",
    "is",
    "namespace",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "transient",
    "true",
    "try",
    "typeof",
    "use",
    "var",
    "void",
    "volatile",
    "while",
    "with",
];

/// `TextParser.isValidIdentifier` (`TextParser.java:1081-1102`):
/// `Character.isJavaIdentifierStart` first, `isJavaIdentifierPart`
/// rest, reserved words rejected. Rust `is_alphabetic`/
/// `is_alphanumeric` approximate the Java Unicode classes (Java
/// also admits currency symbols and combining marks).
fn is_valid_identifier(piece: &str) -> bool {
    let mut chars = piece.chars();
    match chars.next() {
        Some(first) if first.is_alphabetic() || first == '_' || first == '$' => {}
        _ => return false,
    }
    chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$')
        && !AS3_RESERVED_WORDS.contains(&piece)
}

/// `SourcePath.checkValidPackageName` (`SourcePath.java:325-340`):
/// equal paths pass; otherwise the longer string minus the
/// shorter's length must tokenize (on `File.separator`, empties
/// skipped by `StringTokenizer`) into valid identifiers.
fn check_valid_package_name(path1: &str, path2: &str) -> bool {
    if path1 == path2 {
        return true;
    }
    let (longer, shorter) = if path1.len() > path2.len() {
        (path1, path2)
    } else {
        (path2, path1)
    };
    let Some(remainder) = longer.get(shorter.len()..) else {
        return false;
    };
    remainder
        .split('/')
        .filter(|piece| !piece.is_empty())
        .all(is_valid_identifier)
}

impl SourcePath {
    /// Append one `addPathElements` batch: collect overlap
    /// warnings against the already-accepted directories, then
    /// append verbatim. Port `directories` keeps every entry
    /// (Java would not list non-directories at all); only the
    /// warning computation restricts participation to existing
    /// directories, as Java's `f.isDirectory()` gate does.
    pub(crate) fn ingest_directories(&mut self, additions: Vec<String>) {
        let mut seen: Vec<String> = self
            .directories
            .iter()
            .filter(|dir| Path::new(dir).is_dir())
            .map(|dir| canonical_or_absolute(dir))
            .filter(|canon| self.covered_parent.as_deref() != Some(canon.as_str()))
            .collect();
        let mut bad_paths = false;
        for dir in &additions {
            if !Path::new(dir).is_dir() {
                continue;
            }
            let canon = canonical_or_absolute(dir);
            if !self.allow_overlap
                && !bad_paths
                && let Some(index) = is_subdirectory_of_index(&canon, &seen)
                && check_valid_package_name(&canon, &seen[index])
            {
                self.warnings.push(ClasspathOverlap {
                    cpath: canon.clone(),
                    directory: seen[index].clone(),
                });
                bad_paths = true;
            }
            seen.push(canon);
        }
        self.directories.extend(additions);
    }

    /// `addApplicationParentToSourcePath` (`SourcePath.java:277-288`):
    /// runs BEFORE the declared batch is ingested (`SourcePath`
    /// ctor `:51-52`, `SourceList.java:65-66`). Java appends the
    /// parent only when no declared entry already covers it
    /// (`FileUtil.isSubdirectoryOf(parent, classPath) == -1`,
    /// `:283`): a covered parent never joins `directories`, so
    /// package derivation relativizes to the covering declared
    /// root instead of the file's own directory. An uncovered
    /// parent joins unchecked (no warning for it) and heads the
    /// list, so declared entries then check against it. The
    /// covered parent is still recorded in `covered_parent` so
    /// later batches warn against the declared cover, never it.
    pub(crate) fn ingest_application_parent(&mut self, parent: String, declared: &[String]) {
        let mut covered = false;
        if Path::new(&parent).is_dir() {
            let canon = canonical_or_absolute(&parent);
            // One-way covered check (`FileUtil.isSubdirectoryOf`
            // `:544-558` via the str variant, as ef68bbc2 staged):
            // parent strictly under an existing declared entry.
            let declared: Vec<String> = declared
                .iter()
                .filter(|dir| Path::new(dir).is_dir())
                .map(|dir| canonical_or_absolute(dir))
                .collect();
            covered = super::sourcepath::is_subdirectory_of_str_index(&canon, &declared).is_some();
            if covered {
                self.covered_parent = Some(canon);
            }
        }
        if !covered {
            // Uncovered: front-insert matches Java's accumulated
            // list (parent appended before the declared batch,
            // `:51-52`); later `seen` derivation sees it first.
            self.directories.insert(0, parent);
        }
    }

    /// Declared directories plus the application parent
    /// (`addApplicationParentToSourcePath`, `SourcePath.java:277-288`):
    /// parent intake runs first (unchecked-or-covered), then the
    /// declared batch ingests against the accumulated list.
    #[must_use]
    pub fn from_directories_and_parent(
        parent: String,
        directories: Vec<String>,
        allow_overlap: bool,
    ) -> Self {
        let mut path = SourcePath {
            allow_overlap,
            ..Self::default()
        };
        path.ingest_application_parent(parent, &directories);
        path.ingest_directories(directories);
        path
    }

    /// `SourcePath.displayWarnings` (`SourcePath.java:601-605`):
    /// the collected overlap warnings in Java log-line shape.
    #[must_use]
    pub fn display_warnings(&self) -> Vec<String> {
        self.warnings
            .iter()
            .map(ClasspathOverlap::display_line)
            .collect()
    }

    /// Typed records for [`Self::display_warnings`].
    #[must_use]
    pub fn warning_records(&self) -> Vec<ReportedRecord> {
        self.warnings
            .iter()
            .map(ClasspathOverlap::reported_record)
            .collect()
    }
}
