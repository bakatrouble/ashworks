//! `flex.toml` serde types for the modern (`flex`) CLI layer.
//!
//! The schema is the pipeline project's schema
//! (`crates/flex-compiler/src/mxmlc/cli/project/types.rs`,
//! `docs/workflow/toml-project.md`) extended with the keys only the
//! modern surface exposes — `include-resource-bundles`, `rsl-domain`,
//! `include-inheritance-dependencies-only`, `benchmark`,
//! `resource-bundle-list`, `link-report`, `diagnostics-format`,
//! `diagnostics-output` and
//! `[project] configname` — plus `defines`, which the pipeline
//! schema already carries (`--compiler.define=`; the modern CLI
//! `--define` spelling landed with the FLEX-2 compiler group).
//! A pipeline-schema file therefore parses
//! unchanged here; the flex-only keys cannot be forwarded to the
//! pipeline's project parser (it rejects unknown keys), which is
//! why this layer consumes the file itself (see `super::exec`).

use serde::Deserialize;

/// One `[[target]]` kind. `application` is the default when `kind`
/// is omitted; libraries route through `compc` (see
/// `docs/workflow/toml-project.md`, "Execution"); `xfl` targets
/// an XFL project package (`.xfl`/`.fla` archive, or a loose
/// directory carrying `DOMDocument.xml`) compiled through the
/// same `mxmlc` file-spec path, which detects XFL targets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetKind {
    /// An application SWF (the `mxmlc` file-spec shape).
    #[default]
    Application,
    /// A library target (compiled via `compc` to a `.swc`).
    Library,
    /// An XFL project target (compiled via the `mxmlc`
    /// file-spec path's XFL producer).
    Xfl,
}

impl TargetKind {
    /// The `flex.toml` spelling (`application` / `library` /
    /// `xfl`).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Application => "application",
            Self::Library => "library",
            Self::Xfl => "xfl",
        }
    }
}

/// One extra movie frame: the pipeline's `frames.frame` list form
/// (`label` first, then class names).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameDef {
    /// Frame label.
    pub label: String,
    /// Frame class names (dotted, as on the CLI).
    pub classes: Vec<String>,
}

/// Shared compiler options (`[compiler]` defaults and per-target
/// `compiler` tables). Every field is optional; list fields
/// concatenate across layers (project defaults, then the target's
/// own entries, then explicit CLI values), scalar fields are
/// overridden by the next layer that sets them — the pipeline
/// project's rule (`docs/workflow/toml-project.md`, "Precedence").
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct CompilerOptions {
    /// Source-path roots (`--source-path`, list).
    #[serde(default)]
    pub source_path: Vec<String>,
    /// Library SWC paths (`--compiler.library-path`, list).
    #[serde(default)]
    pub library_path: Vec<String>,
    /// Extern SWC paths (`--compiler.external-library-path`, list).
    #[serde(default)]
    pub external_library_path: Vec<String>,
    /// Locales (`--locale`, list).
    #[serde(default)]
    pub locale: Vec<String>,
    /// Theme files (`--theme`, list).
    #[serde(default)]
    pub theme: Vec<String>,
    /// Namespace mappings `uri,manifest` (`--namespace`, list).
    #[serde(default)]
    pub namespace: Vec<String>,
    /// Config files over the defaults (`--load-config`, list).
    #[serde(default)]
    pub load_config: Vec<String>,
    /// SWCs force-loaded at link (`--compiler.include-libraries`, list).
    #[serde(default)]
    pub include_libraries: Vec<String>,
    /// Resource bundles to include (`--include-resource-bundles`,
    /// list; flex-only key, no pipeline-schema counterpart).
    #[serde(default)]
    pub include_resource_bundles: Vec<String>,
    /// RSL bindings `swc,url[,failover]`
    /// (`--runtime-shared-library-path`, list).
    #[serde(default)]
    pub runtime_shared_library_path: Vec<String>,
    /// RSL URLs without a SWC (`--runtime-shared-libraries`, list).
    #[serde(default)]
    pub runtime_shared_libraries: Vec<String>,
    /// RSL application domains `swc,domain` (`--rsl-domain`, list;
    /// flex-only key).
    #[serde(default)]
    pub rsl_domain: Vec<String>,
    /// `NAMESPACE::name,value` defines (`--define`, list; translated
    /// to `--compiler.define=`).
    #[serde(default)]
    pub defines: Vec<String>,
    /// Extern classes (`--externs`, list).
    #[serde(default)]
    pub externs: Vec<String>,
    /// Forced-include classes (`--includes`, list).
    #[serde(default)]
    pub includes: Vec<String>,
    /// Kept AS3 metadata names (`--compiler.keep-as3-metadata`, list).
    #[serde(default)]
    pub keep_as3_metadata: Vec<String>,
    /// Extra movie frames (`--frames.frame`, list).
    #[serde(default)]
    pub frames: Vec<FrameDef>,

    /// Target player version, e.g. `"27.0"` (`--target-player`).
    pub target_player: Option<String>,
    /// SWF version (`--swf-version`, integer, as in the pipeline
    /// schema; the CLI flag spelling forwards strings verbatim).
    pub swf_version: Option<u32>,
    /// Generate debuggable SWFs (`--debug`).
    pub debug: Option<bool>,
    /// Post-link optimization (`--optimize`).
    pub optimize: Option<bool>,
    /// Strict checking (`--strict`).
    pub strict: Option<bool>,
    /// Accessible SWFs (`--accessible`; pipeline-schema key with no
    /// modern CLI flag, so no CLI occurrence can override it here).
    pub accessible: Option<bool>,
    /// Network sandbox bit (`--use-network`).
    pub use_network: Option<bool>,
    /// Warnings toggle (`--warnings`; no modern CLI flag).
    pub warnings: Option<bool>,
    /// AS3 warnings (`--show-actionscript-warnings`; no modern flag).
    pub show_actionscript_warnings: Option<bool>,
    /// Binding warnings (`--show-binding-warnings`; no modern flag).
    pub show_binding_warnings: Option<bool>,
    /// Deprecation warnings (`--show-deprecation-warnings`; no flag).
    pub show_deprecation_warnings: Option<bool>,
    /// Keep generated ActionScript
    /// (`--keep-generated-actionscript`; no modern flag).
    pub keep_generated_actionscript: Option<bool>,
    /// Statically link RSL SWCs
    /// (`--static-link-runtime-shared-libraries`).
    pub static_link_runtime_shared_libraries: Option<bool>,
    /// Only pull inheritance dependencies
    /// (`--include-inheritance-dependencies-only`; flex-only key,
    /// no pipeline-schema counterpart).
    pub include_inheritance_dependencies_only: Option<bool>,
    /// Benchmark timings (`--benchmark`; flex-only key).
    pub benchmark: Option<bool>,
    /// Resource-bundle list destination
    /// (`--resource-bundle-list`; flex-only key).
    pub resource_bundle_list: Option<String>,
    /// `[width, height]` stage size (`--default-size`).
    pub default_size: Option<Vec<i64>>,
    /// Background color as an integer (`--default-background-color`;
    /// `0xFF0000` in TOML is an int).
    pub default_background_color: Option<u32>,
    /// Default frame rate (`--default-frame-rate`).
    pub default_frame_rate: Option<i64>,
    /// `[max-recursion-depth, max-execution-time]`
    /// (`--default-script-limits`).
    pub default_script_limits: Option<Vec<i64>>,
    /// Parallel worker count (`--jobs`; integer, numeric string or
    /// `"auto"`, as in the pipeline schema).
    #[serde(default, deserialize_with = "deserialize_jobs")]
    pub jobs: Option<String>,
    /// Link report destination (`--link-report`; flex-only key).
    pub link_report: Option<String>,
    /// Structured diagnostics format (`--diagnostics-format`;
    /// `text` | `json` | `sarif`; flex-only key).
    pub diagnostics_format: Option<String>,
    /// Structured diagnostics destination (`--diagnostics-output`;
    /// flex-only key).
    pub diagnostics_output: Option<String>,
}

/// Accept a TOML integer, numeric string, or `"auto"` for `jobs`
/// (mirrors the pipeline schema's spelling).
fn deserialize_jobs<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum JobsInput {
        Int(i64),
        Text(String),
    }
    JobsInput::deserialize(deserializer).map(|input| {
        Some(match input {
            JobsInput::Int(value) => value.to_string(),
            JobsInput::Text(value) => value,
        })
    })
}

/// `[project]` section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectSection {
    /// Project name (informational; validated non-empty when present).
    pub name: Option<String>,
    /// Frameworks directory (the Java `flexlib` token); maps to
    /// `--flexlib`. An explicit CLI `--flexlib` wins.
    pub flexlib: Option<String>,
    /// Default config name (`--configname`; flex-only key).
    pub configname: Option<String>,
}

/// One raw `[[target]]` entry as written in the file.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetDef {
    /// Optional target name (unique across targets when present;
    /// selectable via `--target <name>` in project mode).
    pub name: Option<String>,
    /// `application` (default), `library` or `xfl`.
    #[serde(default)]
    pub kind: TargetKind,
    /// Main source file (`.mxml` / `.as` / `.css` as the driver
    /// accepts; for `kind = "xfl"`, an XFL package: `.xfl`/`.fla`
    /// archive or a directory containing `DOMDocument.xml`).
    pub main: String,
    /// Output path; absent derives `<main>.swf` in the driver.
    /// Per-target only: a shared `[compiler]` output would collide
    /// across targets by construction (the pipeline schema's rule).
    pub output: Option<String>,
    /// Per-target compiler options, merged over `[compiler]`.
    #[serde(default)]
    pub compiler: CompilerOptions,
}

/// A parsed `flex.toml` document.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectFile {
    /// `[project]` section.
    #[serde(default)]
    pub project: ProjectSection,
    /// `[compiler]` shared defaults.
    #[serde(default)]
    pub compiler: CompilerOptions,
    /// `[[target]]` entries, in file order.
    #[serde(default, rename = "target")]
    pub targets: Vec<TargetDef>,
}
