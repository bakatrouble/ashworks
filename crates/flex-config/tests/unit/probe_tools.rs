//! Java probe adaptations for `compres-tools-probe`:
//! `ToolsConfiguration` defaults + dump-config rendering,
//! `LicensesConfiguration` license variable shape, and
//! `CommandLineConfiguration` dump-config variable
//! (`ToolsConfiguration.java:300-340`, `LicensesConfiguration.java:38-72`,
//! `CommandLineConfiguration.java:180-240`).

use flex_config::strict::validate_text;
use flex_config::{FlexConfig, Source, Tracked};

#[test]
fn tools_defaults_match_java_field_defaults() {
    // `ToolsConfiguration.warnings` field default true;
    // `CompilerConfiguration` as3/strict defaults true, es false
    // (the `BadAS3ESCombination` arm in `ToolsConfiguration.validate`
    // therefore passes on defaults). `output` is unset until
    // `-output`/`cfgOutput` provides it.
    let config = FlexConfig::defaults();
    assert!(config.compiler.as3.value);
    assert!(!config.compiler.es.value);
    assert!(config.compiler.strict.value);
    assert!(config.compiler.warnings.value);
    assert!(config.output.is_none());
    assert_eq!(config.compiler.locale.value, vec!["en_US".to_string()]);
}

#[test]
fn dump_xml_substitutes_tracked_scalar_values() {
    // `ToolsConfiguration.validateDumpConfig` writes
    // `FileConfigurator.formatBuffer(...)` to the `-dump-config`
    // file: tracked values replace the template defaults.
    let mut config = FlexConfig::defaults();
    config.compiler.as3 = Tracked::new(false, Source::Cli);
    config.compiler.es = Tracked::new(true, Source::Cli);
    let dumped = config.dump_xml();
    assert!(dumped.contains("<as3>false</as3>"), "{dumped}");
    assert!(dumped.contains("<es>true</es>"), "{dumped}");
    assert!(dumped.contains("<strict>true</strict>"), "{dumped}");
}

#[test]
fn licenses_license_var_requires_product_and_serial() {
    // `LicensesConfiguration.cfgLicense(product, serialNumber)` /
    // `getLicenseInfo` args `{"product", "serial-number"}`,
    // allowMultiple: repeated `<license>` entries accumulate into
    // the license map.
    validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><licenses>\
         <license><product>prod</product><serial-number>serial</serial-number></license>\
         <license><product>prod2</product><serial-number>serial2</serial-number></license>\
         </licenses></flex-config>\n",
    )
    .expect("two license entries must validate");
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><licenses>\
         <license><product>prod</product></license>\
         </licenses></flex-config>\n",
    )
    .unwrap_err();
    // By-name arm (`FileConfigurator.java:436-448`): the single
    // `product` item satisfies the by-name loop, then
    // `ConfigurationBuffer.setVar` reports the count mismatch.
    assert_eq!(
        err.body,
        "configuration variable 'licenses.license' expected 2 argument(s), got 1"
    );
}

#[test]
fn dump_config_var_is_a_single_filename() {
    // `ToolsConfiguration.getDumpConfigInfo`: one `filename`
    // argument, advanced/displayed (`cfgDumpConfig` stores the
    // output-resolved path).
    validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><dump-config>dumped.xml</dump-config></flex-config>\n",
    )
    .expect("dump-config filename must validate");
}
