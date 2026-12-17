//! Fabricated-corpus area indexes and fingerprint loading.
//!
//! One entry per area in `tests/fabricated/<area>` (as3, cli-config,
//! css-media, link-swc, mutation, mxml, i18n, theme, optimizer). Index TSVs differ slightly per area
//! (`cases.tsv` at the area root, except cli-config and mxml which keep it
//! at `cases/cases.tsv`); fingerprint files are `fingerprint.json`, except
//! cli-config and mxml which use `expect.json` with `stdout`/`stderr` keys.
//! JSON is scanned by hand (stdlib only, no serde).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::path::{Path, PathBuf};

use super::json::{
    json_bool, json_has_key, json_int, json_opt_string, json_string, json_string_array,
    json_string_map, json_swc_entries, json_tag_array,
};
use super::link::SizeMode;
use super::tags::TagTable;

/// One fabricated area.
#[derive(Debug, Clone, Copy)]
pub struct Area {
    /// Short id used in the JSONL report (`as3`, `cli-config`, ...).
    pub name: &'static str,
    /// Repo-relative index TSV (`id\tcommand\tfingerprint...`).
    pub index: &'static str,
    /// Repo-relative dir the index's fingerprint column is relative to.
    pub base: &'static str,
    /// Stdout key in the fingerprint file.
    pub stdout_key: &'static str,
    /// Stderr key in the fingerprint file.
    pub stderr_key: &'static str,
    /// SWF tag-name table for this area.
    pub table: TagTable,
    /// Inject `-link-report`/`-output` when the reference command lacks
    /// them (as3/css-media/mutation/link-swc always compile with both).
    pub inject_lr_output: bool,
    /// Link-report size masking for this area's canon.
    pub size_mode: SizeMode,
    /// Read `case.json` `tags == "names"` (cli-config resource-module
    /// volatility: names-only tags, masked link sizes).
    pub cli_names_flag: bool,
    /// Apply `Debug` link size masking when the case is `swf_volatile`
    /// (as3 `-debug` cases were blessed with `mask_sizes`).
    pub debug_sizes_on_volatile: bool,
}

/// All nine fabricated areas.
pub const AREAS: [Area; 9] = [
    Area {
        name: "as3",
        index: "tests/fabricated/as3/cases.tsv",
        base: "tests/fabricated/as3",
        stdout_key: "stdout_norm",
        stderr_key: "stderr_norm",
        table: TagTable::As3,
        inject_lr_output: true,
        size_mode: SizeMode::Keep,
        cli_names_flag: false,
        debug_sizes_on_volatile: true,
    },
    Area {
        name: "cli-config",
        index: "tests/fabricated/cli-config/cases/cases.tsv",
        base: "tests/fabricated/cli-config/cases",
        stdout_key: "stdout",
        stderr_key: "stderr",
        table: TagTable::Mxml,
        inject_lr_output: false,
        size_mode: SizeMode::Keep,
        cli_names_flag: true,
        debug_sizes_on_volatile: false,
    },
    Area {
        name: "css-media",
        index: "tests/fabricated/css-media/cases.tsv",
        base: "tests/fabricated/css-media",
        stdout_key: "stdout_norm",
        stderr_key: "stderr_norm",
        table: TagTable::Css,
        inject_lr_output: true,
        size_mode: SizeMode::HashScripts,
        cli_names_flag: false,
        debug_sizes_on_volatile: false,
    },
    Area {
        name: "link-swc",
        index: "tests/fabricated/link-swc/cases.tsv",
        base: "tests/fabricated/link-swc",
        stdout_key: "stdout_norm",
        stderr_key: "stderr_norm",
        table: TagTable::Css,
        inject_lr_output: true,
        size_mode: SizeMode::Keep,
        cli_names_flag: false,
        debug_sizes_on_volatile: false,
    },
    Area {
        name: "mutation",
        index: "tests/fabricated/mutation/cases.tsv",
        base: "tests/fabricated/mutation",
        stdout_key: "stdout_norm",
        stderr_key: "stderr_norm",
        table: TagTable::Mxml,
        inject_lr_output: true,
        size_mode: SizeMode::Keep,
        cli_names_flag: false,
        debug_sizes_on_volatile: false,
    },
    Area {
        name: "mxml",
        index: "tests/fabricated/mxml/cases/cases.tsv",
        base: "tests/fabricated/mxml/cases",
        stdout_key: "stdout",
        stderr_key: "stderr",
        table: TagTable::Mxml,
        inject_lr_output: false,
        size_mode: SizeMode::Keep,
        cli_names_flag: false,
        debug_sizes_on_volatile: false,
    },
    Area {
        name: "i18n",
        index: "tests/fabricated/i18n/cases.tsv",
        base: "tests/fabricated/i18n",
        stdout_key: "stdout_norm",
        stderr_key: "stderr_norm",
        table: TagTable::Css,
        inject_lr_output: true,
        size_mode: SizeMode::HashScripts,
        cli_names_flag: false,
        debug_sizes_on_volatile: false,
    },
    Area {
        name: "theme",
        index: "tests/fabricated/theme/cases.tsv",
        base: "tests/fabricated/theme",
        stdout_key: "stdout_norm",
        stderr_key: "stderr_norm",
        table: TagTable::Css,
        inject_lr_output: true,
        size_mode: SizeMode::HashScripts,
        cli_names_flag: false,
        debug_sizes_on_volatile: false,
    },
    Area {
        name: "optimizer",
        index: "tests/fabricated/optimizer/cases.tsv",
        base: "tests/fabricated/optimizer",
        stdout_key: "stdout_norm",
        stderr_key: "stderr_norm",
        table: TagTable::Css,
        inject_lr_output: true,
        size_mode: SizeMode::HashScripts,
        cli_names_flag: false,
        debug_sizes_on_volatile: false,
    },
];

/// One expected case: the reference fingerprint plus staging locations.
///
/// The four bool flags are independent per-case volatility switches (each
/// maps to one reference `rebless.sh --check` rule); folding them into a
/// bitfield would obscure the fingerprint mapping.
#[allow(
    clippy::struct_excessive_bools,
    reason = "four independent per-case volatility flags, see above"
)]
#[derive(Debug, Clone)]
pub struct CaseInput {
    pub area: &'static str,
    pub id: String,
    pub dir: PathBuf,
    pub cmd: Vec<String>,
    pub exit: i64,
    pub stdout_exp: String,
    pub stderr_exp: String,
    pub link_sha: Option<String>,
    pub dump_sha: Option<String>,
    /// Expected tag entries: `(name, size)`; `size == None` marks the
    /// names-only volatile entries.
    pub tags: Vec<(String, Option<u64>)>,
    /// Canonical ABC SHA-256 per DoABC tag, in tag order (Tier A).
    /// `None` = fingerprint predates the field (size-compare fallback);
    /// `Some(vec)` = hash-compare DoABC tags (size ignored for them).
    pub swf_abc_sha256: Option<Vec<String>>,
    /// Reference-declared volatility: tag sizes jitter run to run.
    pub swf_volatile: bool,
    /// cli-config `case.json` `tags == "names"`.
    pub names_only: bool,
    pub table: TagTable,
    /// Compc SWC fingerprint: entries `(name, size)`; sizes ignored when
    /// `swc_volatile`.
    pub swc_entries: Vec<(String, Option<u64>)>,
    /// Reference-declared SWC volatility: entry sizes jitter run to run.
    pub swc_volatile: bool,
    /// Normalized `catalog.xml` SHA-256.
    pub catalog_sha: Option<String>,
    /// Masked decompressed-body digest per SWF entry (`SWC-MASKED-BODY`);
    /// empty when the fingerprint predates the field (size compare).
    pub swc_masked: std::collections::BTreeMap<String, String>,
    pub inject_lr_output: bool,
    pub size_mode: SizeMode,
    pub debug_sizes_on_volatile: bool,
    // Fingerprint-declared `link_sizes_masked` is folded into
    // `size_mode` at load (Debug masking); no field is kept for it.
    /// Fingerprint-declared (`catalog_scripts_sorted`): the SWC
    /// catalog digest sorts `<script>` blocks (producer declaration
    /// order is not observable; the catalog maps defs to scripts by
    /// name). Declared only on the rebless-a SWC cases.
    pub catalog_scripts_sorted: bool,
}

/// Workspace root: walk up from this crate until the `tests/corpus.tsv`
/// marker file appears (same marker as [`golden_harness::corpus`]; a plain
/// `tests/fabricated` dir check would stop at this crate's own test dir).
#[must_use]
pub fn workspace_root() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        if dir.join("tests").join("corpus.tsv").is_file() {
            return dir;
        }
        assert!(
            dir.pop(),
            "workspace root not found above CARGO_MANIFEST_DIR"
        );
    }
}

/// Load every case of one area (index order).
pub fn load_area(root: &Path, area: &Area) -> Vec<CaseInput> {
    let tsv = std::fs::read_to_string(root.join(area.index)).unwrap_or_else(|e| {
        panic!("read {}: {e}", root.join(area.index).display());
    });
    let mut out = Vec::new();
    for (lineno, line) in tsv.lines().enumerate() {
        if lineno == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        assert!(
            cols.len() >= 3,
            "bad {} line {}: want >=3 tab columns",
            area.index,
            lineno + 1
        );
        let id = cols[0].to_string();
        let fp_rel = cols[2];
        let fp_path = root.join(area.base).join(fp_rel);
        let dir = fp_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let text = std::fs::read_to_string(&fp_path).unwrap_or_else(|e| {
            panic!("read {}: {e}", fp_path.display());
        });
        let mut names_only = false;
        if area.cli_names_flag {
            let meta = std::fs::read_to_string(dir.join("case.json")).unwrap_or_default();
            names_only = json_string(&meta, "tags") == Some("names".to_string());
        }
        let link_sizes_masked = json_bool(&text, "link_sizes_masked").unwrap_or(false);
        out.push(CaseInput {
            area: area.name,
            id,
            dir,
            cmd: json_string_array(&text, "command"),
            exit: json_int(&text, "exit").unwrap_or(-99),
            stdout_exp: json_string(&text, area.stdout_key).unwrap_or_default(),
            stderr_exp: json_string(&text, area.stderr_key).unwrap_or_default(),
            link_sha: json_opt_string(&text, "link_report_sha256"),
            dump_sha: json_opt_string(&text, "dump_sha256"),
            tags: json_tag_array(&text),
            swf_abc_sha256: json_has_key(&text, "swf_abc_sha256")
                .then(|| json_string_array(&text, "swf_abc_sha256")),
            swf_volatile: json_bool(&text, "swf_volatile").unwrap_or(false),
            names_only,
            table: area.table,
            inject_lr_output: area.inject_lr_output,
            size_mode: size_mode_for(area, names_only, link_sizes_masked),
            swc_entries: json_swc_entries(&text),
            swc_volatile: json_bool(&text, "swc_volatile").unwrap_or(false),
            catalog_sha: json_opt_string(&text, "catalog_sha256"),
            swc_masked: json_string_map(&text, "swf_masked_sha256"),
            debug_sizes_on_volatile: area.debug_sizes_on_volatile,
            catalog_scripts_sorted: json_bool(&text, "catalog_scripts_sorted").unwrap_or(false),
        });
    }
    out
}

fn size_mode_for(area: &Area, names_only: bool, link_sizes_masked: bool) -> SizeMode {
    if link_sizes_masked {
        // Declared per case: mask script sizes (both attributes).
        SizeMode::Debug
    } else if area.cli_names_flag && names_only {
        SizeMode::All
    } else {
        area.size_mode
    }
}
