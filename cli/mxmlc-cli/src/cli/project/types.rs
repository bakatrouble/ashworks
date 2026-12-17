//! `flex.toml` serde types (see `schema` for parsing/validation and
//! `docs/workflow/toml-project.md` for the full schema reference).

use serde::Deserialize;

/// One `[[target]]` kind. `application` is the default when `kind` is
/// omitted. Applications compile through the `mxmlc` driver;
/// libraries route through `compc` (see `docs/workflow/toml-project.md`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetKind {
    /// An application SWF (the `mxmlc` file-spec shape).
    #[default]
    Application,
    /// A library target (compiled via `compc` to a `.swc`).
    Library,
}

impl TargetKind {
    /// The `flex.toml` spelling (`application` / `library`).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Application => "application",
            Self::Library => "library",
        }
    }
}

/// One extra movie frame: Java `frames.frame` (`FramesConfiguration.java:69`
/// `cfgFrame`: first arg is the label, the rest are class names, at least
/// two args total).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameDef {
    /// Frame label.
    pub label: String,
    /// Frame class names (dotted, as on the CLI).
    pub classes: Vec<String>,
}

/// Shared compiler options (`[compiler]` defaults and per-target
/// `compiler` tables). Every field is optional; list fields concatenate
/// across layers (Java `merge` semantics, e.g. `cfgSourcePath`
/// `CompilerConfiguration.java:1983`, `cfgLocale` `:1249`), scalar fields
/// are overridden by the next layer that sets them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct CompilerOptions {
    /// Source-path roots (`compiler.source-path`).
    #[serde(default)]
    pub source_path: Vec<String>,
    /// Library SWC paths (`compiler.library-path`).
    #[serde(default)]
    pub library_path: Vec<String>,
    /// Extern SWC paths (`compiler.external-library-path`).
    #[serde(default)]
    pub external_library_path: Vec<String>,
    /// Locales (`compiler.locale`, list).
    #[serde(default)]
    pub locale: Vec<String>,
    /// Theme files (`compiler.theme`, list).
    #[serde(default)]
    pub theme: Vec<String>,
    /// Namespace mappings `uri,manifest` (`compiler.namespaces.namespace`).
    #[serde(default)]
    pub namespace: Vec<String>,
    /// Config files (`-load-config`, list; see precedence docs).
    #[serde(default)]
    pub load_config: Vec<String>,
    /// Force-loaded libraries (`compiler.include-libraries`, list).
    #[serde(default)]
    pub include_libraries: Vec<String>,
    /// RSL bindings `swc,url[,failover]` (list).
    #[serde(default)]
    pub runtime_shared_library_path: Vec<String>,
    /// RSL URLs without a SWC (list).
    #[serde(default)]
    pub runtime_shared_libraries: Vec<String>,
    /// `NAMESPACE::name,value` defines (`compiler.define`, list).
    #[serde(default)]
    pub defines: Vec<String>,
    /// Extern classes (list).
    #[serde(default)]
    pub externs: Vec<String>,
    /// Forced-include classes (list).
    #[serde(default)]
    pub includes: Vec<String>,
    /// Kept AS3 metadata names (list; Java unions the layers).
    #[serde(default)]
    pub keep_as3_metadata: Vec<String>,
    /// Extra movie frames (`frames.frame`, list).
    #[serde(default)]
    pub frames: Vec<FrameDef>,
    /// Target player version, e.g. `"27.0"`.
    pub target_player: Option<String>,
    /// SWF version (integer).
    pub swf_version: Option<u32>,
    /// Generate debuggable SWFs (`compiler.debug`).
    pub debug: Option<bool>,
    /// Post-link optimization (`compiler.optimize`).
    pub optimize: Option<bool>,
    /// Strict checking (`compiler.strict`).
    pub strict: Option<bool>,
    /// Allow overlapping source-path entries
    /// (`compiler.allow-source-path-overlap`).
    pub allow_source_path_overlap: Option<bool>,
    /// Accessible SWFs (`compiler.accessible`).
    pub accessible: Option<bool>,
    /// Network sandbox bit (`use-network`).
    pub use_network: Option<bool>,
    /// Warnings toggle (`-warnings`, `ToolsConfiguration.java:311`).
    pub warnings: Option<bool>,
    /// ASC warnings (`compiler.show-actionscript-warnings`).
    pub show_actionscript_warnings: Option<bool>,
    /// Binding warnings (`compiler.show-binding-warnings`).
    pub show_binding_warnings: Option<bool>,
    /// Deprecation warnings (`compiler.show-deprecation-warnings`).
    pub show_deprecation_warnings: Option<bool>,
    /// Keep generated ActionScript (`compiler.keep-generated-actionscript`).
    pub keep_generated_actionscript: Option<bool>,
    /// Statically link RSL SWCs (list-shaped flag in Java, bool here).
    pub static_link_runtime_shared_libraries: Option<bool>,
    /// `[width, height]` half-open stage size (`default-size`).
    pub default_size: Option<Vec<i64>>,
    /// Background color as an integer (`0xFF0000` in TOML is an int).
    pub default_background_color: Option<u32>,
    /// Default frame rate.
    pub default_frame_rate: Option<i64>,
    /// `[max-recursion-depth, max-execution-time]`.
    pub default_script_limits: Option<Vec<i64>>,
    /// Benchmark timings (`-benchmark`, top-level `Configuration` var).
    pub benchmark: Option<bool>,
    /// Benchmark detail level (`-benchmark-compiler-details`, int;
    /// >0 coarse phase lines, >4 per-source lines).
    pub benchmark_compiler_details: Option<i64>,
    /// Parallel worker count (port-only `-jobs`; slice 3a). Accepts
    /// an integer (`jobs = 4`), a numeric string, or `"auto"`
    /// (available parallelism); stored verbatim as the CLI scalar
    /// and range-validated by the driver like a CLI `-jobs`.
    #[serde(default, deserialize_with = "deserialize_jobs")]
    pub jobs: Option<String>,
}

/// Accept a TOML integer, numeric string, or `"auto"` for `jobs`.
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
    /// Frameworks directory (the Java `flexlib` token,
    /// `Mxmlc.java:593-607`); maps to `--flexlib`.
    pub flexlib: Option<String>,
}

/// One raw `[[target]]` entry as written in the file.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetDef {
    /// Optional target name (unique across targets when present).
    pub name: Option<String>,
    /// `application` (default) or `library`.
    #[serde(default)]
    pub kind: TargetKind,
    /// Main source file (`.mxml` / `.as` / `.css` as the driver accepts).
    pub main: String,
    /// Output path; absent derives `<main>.swf` in the driver
    /// (`Mxmlc.java:471-500` `getOutputFile`).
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
