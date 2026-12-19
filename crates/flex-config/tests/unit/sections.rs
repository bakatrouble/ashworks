//! Slice-2 section typing (FLEX-316): defaults, file layer,
//! CLI precedence, dump rendering, and the shipped SDK
//! `flex-config.xml` parsing through the extended model.

use flex_config::{CliOverrides, FlexConfig, Source, TokenContext};

fn tokens() -> TokenContext {
    TokenContext::new("/sdk/frameworks".to_string(), "flex".to_string())
}

const FILE_XML: &str = r#"<?xml version="1.0"?>
<flex-config>
  <compiler>
    <compress>false</compress>
    <source-path>
      <path-element>src/one</path-element>
      <path-element>${flexlib}/src/two</path-element>
    </source-path>
    <define>
      <name>CONFIG::debugging</name>
      <value>true</value>
    </define>
    <services>services/one.xml</services>
    <services>services/two.xml</services>
    <fonts>
      <flash-type>false</flash-type>
      <local-font-paths>
        <path-element>/fonts/local</path-element>
      </local-font-paths>
    </fonts>
    <mxml>
      <compatibility-version>4.0.0</compatibility-version>
      <qualified-type-selectors>false</qualified-type-selectors>
    </mxml>
    <namespaces>
      <namespace>
        <uri>library://example.com/widgets</uri>
        <manifest>widgets-manifest.xml</manifest>
      </namespace>
    </namespaces>
    <theme>
      <filename>themes/mine.css</filename>
    </theme>
  </compiler>
  <default-size>
    <width>800</width>
    <height>600</height>
  </default-size>
  <default-frame-rate>30</default-frame-rate>
  <use-network>false</use-network>
  <externs>
    <symbol>com.example.Extern</symbol>
  </externs>
  <frames>
    <frame>
      <label>main</label>
      <classname>com.example.Main</classname>
    </frame>
  </frames>
  <licenses>
    <license>
      <product>flex</product>
      <serial-number>SERIAL-1</serial-number>
    </license>
  </licenses>
  <metadata>
    <title>My App</title>
    <language>en_US</language>
    <language>fr_FR</language>
    <contributor>Alice</contributor>
  </metadata>
  <runtime-shared-library-path>
    <path-element>libs/a.swc</path-element>
    <rsl-url>a.swf</rsl-url>
  </runtime-shared-library-path>
  <runtime-shared-library-path>
    <path-element>libs/b.swc</path-element>
    <rsl-url>b.swf</rsl-url>
  </runtime-shared-library-path>
</flex-config>
"#;

#[test]
fn slice2_defaults_match_java_field_defaults() {
    let config = FlexConfig::defaults();
    assert!(config.compiler.compress.value);
    assert!(config.compiler.enable_runtime_design_layers.value);
    assert!(config.compiler.isolate_styles.value);
    assert!(config.compiler.show_invalid_css_property_warnings.value);
    assert!(config.compiler.fonts_flash_type.value);
    assert!(config.compiler.mxml_qualified_type_selectors.value);
    assert!(!config.compiler.doc.value);
    assert!(!config.compiler.incremental.value);
}

#[test]
fn slice2_section_defaults_match_java_field_defaults() {
    let config = FlexConfig::defaults();
    assert!(config.movie_defaults.use_network.value);
    assert!(config.swc_rsl.static_link_runtime_shared_libraries.value);
    assert!(config.generate_frame_loader.value);
    assert!(!config.optimizer.optimize.value);
    assert!(config.compiler.context_root.is_none());
    assert!(config.movie_defaults.default_size.is_none());
    assert!(config.metadata.title.is_none());
    assert!(config.swc_rsl.externs.value.is_empty());
    assert_eq!(config.compiler.compress.source, Source::Defaults);
}

#[test]
fn slice2_file_layer_types_compiler_and_top_sections() {
    let mut config = FlexConfig::defaults();
    config
        .apply_file(FILE_XML, &tokens())
        .expect("file layer applies");
    let c = &config.compiler;
    assert!(!c.compress.value);
    assert_eq!(c.compress.source, Source::File);
    assert_eq!(c.source_path.value, ["src/one", "/sdk/frameworks/src/two"]);
    assert_eq!(c.define.value, ["CONFIG::debugging,true"]);
    assert_eq!(c.services.value, ["services/one.xml", "services/two.xml"]);
    assert!(!c.fonts_flash_type.value);
    assert_eq!(c.fonts_local_font_paths.value, ["/fonts/local"]);
    assert_eq!(
        c.mxml_compatibility_version
            .as_ref()
            .map(|t| t.value.as_str()),
        Some("4.0.0")
    );
    assert!(!c.mxml_qualified_type_selectors.value);
    assert_eq!(
        c.namespaces_namespace.value,
        ["library://example.com/widgets,widgets-manifest.xml"]
    );
    assert_eq!(c.theme.value, ["themes/mine.css"]);
}
fn file_layer_config() -> FlexConfig {
    let mut config = FlexConfig::defaults();
    config.apply_file(FILE_XML, &tokens()).unwrap();
    config
}

#[test]
fn slice2_file_layer_types_top_sections() {
    let config = file_layer_config();
    let movie = &config.movie_defaults;
    assert_eq!(
        movie.default_size.as_ref().map(|t| t.value.clone()),
        Some(vec!["800".to_string(), "600".to_string()])
    );
    assert_eq!(
        movie.default_frame_rate.as_ref().map(|t| t.value.as_str()),
        Some("30")
    );
    assert!(!movie.use_network.value);
    let swc = &config.swc_rsl;
    assert_eq!(swc.externs.value, ["com.example.Extern"]);
    assert_eq!(swc.frames_frame.value, ["main,com.example.Main"]);
    assert_eq!(
        swc.runtime_shared_library_path.value,
        ["libs/a.swc,a.swf", "libs/b.swc,b.swf"]
    );
    assert_eq!(config.licenses_license.value, ["flex,SERIAL-1"]);
    assert_eq!(
        config.metadata.title.as_ref().map(|t| t.value.as_str()),
        Some("My App")
    );
    assert_eq!(config.metadata.language.value, ["en_US", "fr_FR"]);
    assert_eq!(config.metadata.contributor.value, ["Alice"]);
}

#[test]
fn slice2_cli_layer_wins_over_file_layer() {
    let cli = CliOverrides {
        compress: Some(true),
        source_path: Some(vec!["cli/src".to_string()]),
        default_frame_rate: Some("60".to_string()),
        metadata_title: Some("CLI Title".to_string()),
        optimizer_passes: Some(vec!["dce".to_string()]),
        ..CliOverrides::default()
    };
    let config = FlexConfig::resolve(&[(FILE_XML, &tokens())], &cli).expect("resolve");
    assert!(config.compiler.compress.value);
    assert_eq!(config.compiler.compress.source, Source::Cli);
    assert_eq!(config.compiler.source_path.value, ["cli/src"]);
    assert_eq!(
        config
            .movie_defaults
            .default_frame_rate
            .as_ref()
            .map(|t| t.value.as_str()),
        Some("60")
    );
    assert_eq!(
        config.metadata.title.as_ref().map(|t| t.value.as_str()),
        Some("CLI Title")
    );
    assert_eq!(config.optimizer.passes.value, ["dce"]);
    // Untouched file values survive the CLI pass.
    assert_eq!(config.compiler.theme.value, ["themes/mine.css"]);
}

#[test]
fn slice2_dump_renders_only_set_values() {
    let defaults_dump = FlexConfig::defaults().dump_xml();
    assert!(
        defaults_dump.contains("compiler.compress usage"),
        "unset compress keeps the template usage form"
    );
    assert!(defaults_dump.contains("<default-frame-rate>24</default-frame-rate>"));

    let mut config = FlexConfig::defaults();
    config
        .apply_file(FILE_XML, &tokens())
        .expect("file layer applies");
    let dump = config.dump_xml();
    assert!(dump.contains("<compress>false</compress>"), "dump:\n{dump}");
    assert!(
        dump.contains("<path-element>src/one</path-element>"),
        "dump:\n{dump}"
    );
    assert!(dump.contains("<title>My App</title>"), "dump:\n{dump}");
    assert!(dump.contains("<default-frame-rate>30</default-frame-rate>"));
    assert!(dump.contains("<use-network>false</use-network>"));
    assert!(
        dump.contains("<label>main</label>")
            && dump.contains("<classname>com.example.Main</classname>"),
        "dump:\n{dump}"
    );
    assert!(
        dump.contains("<uri>library://example.com/widgets</uri>"),
        "dump:\n{dump}"
    );
}

#[test]
fn slice2_shipped_sdk_config_parses() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets manifest dir");
    let path = std::path::Path::new(&manifest)
        .join("../../apache-flex-sdk-4.16.1-src/frameworks/flex-config.xml");
    let Ok(xml) = std::fs::read_to_string(&path) else {
        // SDK source not present in this checkout (hermetic envs
        // without the SDK tree skip; the worktree setup symlinks it).
        return;
    };
    let mut config = FlexConfig::defaults();
    config
        .apply_file(&xml, &tokens())
        .expect("shipped flex-config.xml parses through the extended model");
    // The shipped file leaves `source-path` commented out (unset)
    // but sets the playerglobal external-library-path entry.
    assert!(config.compiler.source_path.value.is_empty());
    assert!(
        config
            .compiler
            .external_library_path
            .value
            .iter()
            .any(|p| p.contains("playerglobal")),
        "external-library-path from shipped config: {:?}",
        config.compiler.external_library_path.value
    );
    assert_eq!(config.compiler.theme.value, ["themes/Spark/spark.css"]);
    assert!(config.swc_rsl.static_link_runtime_shared_libraries.value);
    assert_eq!(
        config.metadata.title.as_ref().map(|t| t.value.as_str()),
        Some("Apache Flex Application")
    );
    assert!(
        !config.swc_rsl.runtime_shared_library_path.value.is_empty(),
        "repeated RSL path elements fold to entries"
    );
}
