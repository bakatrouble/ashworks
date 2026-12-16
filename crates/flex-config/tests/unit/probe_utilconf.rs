//! Java probe adaptations for the utilconf config/common probes:
//! `FontsConfiguration` setters (`FontsConfiguration.java:254-309`,
//! `Languages.getLanguageRangeInfo` `:159-172`), the `define` named-arg
//! shape (`FileConfigurator.setVar:408-466`), the `namespaces.namespace`
//! var (`NamespacesConfiguration.getNamespaceInfo:154-163`), and the
//! `append` attribute on `compiler.source-path`
//! (`FileConfigurator.Handler.startElement:249-272`).
//!
//! The probes load into a `CompilerConfiguration`-rooted buffer with
//! unqualified names; the strict walker models the `mxmlc`
//! (`ToolsConfiguration`) root, so the same variables appear under
//! their `compiler.`-qualified names here (the shipped
//! `flex-config.xml` shape). Divergences found while adapting (root
//! qualification, `ignoreUnknownItems`, child `file-path`, repeated
//! non-`allowMultiple` vars, manifest-file existence at commit) are
//! recorded in `docs/workflow/probe-adaptation.md`, utilconf slice.

use std::path::PathBuf;

use flex_config::strict::{validate_file, validate_text};
use flex_config::{FlexConfig, TokenContext};

#[test]
fn fonts_setters_accept_probe_values() {
    // Every `FontsConfiguration` setter the probes drive, in the
    // shipped-config nesting: snapshot + cache limits (Strings, so
    // any text is accepted at load), managers/local-font-paths as
    // open lists, both flash-type spellings.
    validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><compiler><fonts>\
         <local-fonts-snapshot>fonts.snapshot</local-fonts-snapshot>\
         <max-cached-fonts>64</max-cached-fonts>\
         <max-glyphs-per-face>500</max-glyphs-per-face>\
         <managers><manager-class>flash.fonts.JREFontManager</manager-class></managers>\
         <local-font-paths><path-element>/usr/share/fonts</path-element></local-font-paths>\
         <flash-type>false</flash-type>\
         <advanced-anti-aliasing>true</advanced-anti-aliasing>\
         </fonts></compiler></flex-config>\n",
    )
    .expect("fonts setter shapes must validate");
}

#[test]
fn language_range_repeats_because_info_allows_multiple() {
    // `Languages.getLanguageRangeInfo`: args {"lang", "range"},
    // `allowMultiple() == true` — two entries accumulate (the
    // `Properties` subclass stores both). Bare text under the var is
    // the empty named-arg list (`FileConfigurator.endElement:360-366`).
    validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><compiler><fonts><languages>\
         <language-range><lang>en</lang><range>0x0020-0x007E</range></language-range>\
         <language-range><lang>fr</lang><range>0x00A0-0x00FF</range></language-range>\
         </languages></fonts></compiler></flex-config>\n",
    )
    .expect("repeated language-range entries must validate");
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><compiler><fonts><languages><language-range>en</language-range></languages></fonts></compiler></flex-config>\n",
    )
    .unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'compiler.fonts.languages.language-range' expected 2 argument(s), got 0"
    );
}

#[test]
fn dump_renders_fonts_defaults_like_format_buffer_values() {
    // `FileConfigurator.formatBuffer` values-present branch: vars the
    // defaults buffer carries render as elements (the shipped
    // `flex-config.xml` values), advanced ones included.
    let dumped = FlexConfig::defaults().dump_xml();
    assert!(
        dumped.contains("<max-cached-fonts>20</max-cached-fonts>"),
        "{dumped}"
    );
    assert!(
        dumped.contains("<max-glyphs-per-face>1000</max-glyphs-per-face>"),
        "{dumped}"
    );
    assert!(
        dumped.contains("<manager-class>flash.fonts.JREFontManager</manager-class>"),
        "{dumped}"
    );
    assert!(
        dumped.contains("<local-fonts-snapshot>${flexlib}/localFonts.ser</local-fonts-snapshot>"),
        "{dumped}"
    );
}

#[test]
fn define_named_args_drive_by_name_assembly() {
    // Probe shape `<define><name>CFG::X</name><value>true</value></define>`:
    // `FileConfigurator.setVar` by-name arm (`:414-432`) assembles in
    // `getVarArgName` order. A one-item list then fails the count
    // check in `ConfigurationBuffer.setVar:144-151`; bare text is the
    // empty-list arm (`endElement:360-366`) before `setVar` runs.
    validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><compiler><define><name>CFG::X</name><value>true</value></define></compiler></flex-config>\n",
    )
    .expect("named define must validate");
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><compiler><define><name>CFG::X</name></define></compiler></flex-config>\n",
    )
    .unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'compiler.define' expected 2 argument(s), got 1"
    );
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><compiler><define>CFG::X,true</define></compiler></flex-config>\n",
    )
    .unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'compiler.define' expected 2 argument(s), got 0"
    );
}

#[test]
fn namespaces_namespace_var_accepts_repeated_entries() {
    // `getNamespaceInfo`: count -1, arg names {"uri", "manifest"},
    // `allowMultiple() == true` — repeated `<namespace>` elements
    // each carry uri + manifest(s) at load level (manifest-file
    // existence is the commit-time `cfgNamespace` resolver check,
    // recorded as a gap).
    validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><compiler><namespaces>\
         <namespace><uri>urn:probe</uri><manifest>one.xml</manifest></namespace>\
         <namespace><uri>urn:other</uri><manifest>two.xml</manifest><manifest>three.xml</manifest></namespace>\
         </namespaces></compiler></flex-config>\n",
    )
    .expect("repeated namespace entries must validate");
}

#[test]
fn source_path_append_true_resolves_beside_config() {
    // Probe arm: `<source-path append="true">` with two path
    // elements. `append="true"` passes the BadAppendValue gate
    // (`startElement:256-272`); entries resolve beside the config
    // file (`getFilePath:168-179` via `cfgSourcePath`).
    let dir =
        std::env::temp_dir().join(format!("flex-config-probe-utilconf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("a")).expect("fixture dir a");
    std::fs::create_dir_all(dir.join("b")).expect("fixture dir b");
    let xml = "<?xml version=\"1.0\"?>\n<flex-config><compiler><source-path append=\"true\">\
               <path-element>a</path-element><path-element>b</path-element>\
               </source-path></compiler></flex-config>\n";
    validate_file(
        xml,
        Some(PathBuf::from(&dir).as_path()),
        &TokenContext::new("", ""),
    )
    .expect("existing appended source-path entries must validate");
    let _ = std::fs::remove_dir_all(&dir);
}
