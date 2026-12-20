//! `staging` config-parsing tests: `parse_extra_config` sections,
//! namespaces, frames, RSL validation and dynamic-RSL planning — all through
//! the public `staging::config`, `staging::validate` and `staging::env`
//! functions.

use flex_compiler::mxmlc::staging::validate;
use flex_compiler::mxmlc::staging::{FrameEntry, RslEntry, config, env};

const FLEX_CONFIG_SNIPPET: &str = r#"<?xml version="1.0"?>
<flex-config>
   <compiler>
      <source-path>
         <path-element>src</path-element>
         <path-element>locale/{locale}</path-element>
      </source-path>
      <namespaces>
         <namespace>
            <uri>library://ns.adobe.com/flex/spark</uri>
            <manifest>spark-manifest.xml</manifest>
         </namespace>
      </namespaces>
      <theme>
         <filename>themes/Spark/spark.css</filename>
      </theme>
   </compiler>
   <runtime-shared-library-path>
      <path-element>libs/framework.swc</path-element>
      <rsl-url>framework_4.16.1.20171115.swf</rsl-url>
   </runtime-shared-library-path>
   <static-link-runtime-shared-libraries>true</static-link-runtime-shared-libraries>
</flex-config>"#;

const MOVIE_CONFIG_SNIPPET: &str = r#"<?xml version="1.0"?>
<flex-config>
   <use-network>false</use-network>
   <default-background-color>0xEEEEEE</default-background-color>
   <default-frame-rate>30</default-frame-rate>
   <default-size><width>800</width><height>600</height></default-size>
   <default-script-limits><max-recursion-depth>2000</max-recursion-depth><max-execution-time>90</max-execution-time></default-script-limits>
   <frames>
      <frame><label>extra</label><className>com.example.One</className><className>com.example.Two</className></frame>
      <frame><label>bare</label></frame>
   </frames>
</flex-config>"#;

#[test]
fn extra_config_parses_all_sections() {
    let extra = config::parse_extra_config(&[FLEX_CONFIG_SNIPPET]);
    assert_eq!(extra.source_path, vec!["src", "locale/{locale}"]);
    assert_eq!(
        extra.namespaces,
        vec![(
            "library://ns.adobe.com/flex/spark".to_string(),
            "spark-manifest.xml".to_string()
        )]
    );
    assert_eq!(extra.themes, vec!["themes/Spark/spark.css"]);
    assert_eq!(extra.rsls.len(), 1);
    assert_eq!(extra.rsls[0].swc, "libs/framework.swc");
    assert_eq!(extra.rsls[0].urls, vec!["framework_4.16.1.20171115.swf"]);
    assert!(extra.static_link_rsl);
}

#[test]
fn extra_config_layers_append_and_flag_flips() {
    let second = "<flex-config><compiler><source-path>\
            <path-element>more</path-element></source-path></compiler>\
            <static-link-runtime-shared-libraries>false</static-link-runtime-shared-libraries>\
            </flex-config>";
    let extra = config::parse_extra_config(&[FLEX_CONFIG_SNIPPET, second]);
    assert_eq!(extra.source_path, vec!["src", "locale/{locale}", "more"]);
    assert!(!extra.static_link_rsl);
}

#[test]
fn rsl_config_without_entries_stays_static() {
    let extra = config::parse_extra_config(&["<flex-config/>"]);
    assert!(extra.rsls.is_empty());
    assert!(extra.static_link_rsl);
}

#[test]
fn movie_sections_parse_when_present() {
    let extra = config::parse_extra_config(&[MOVIE_CONFIG_SNIPPET]);
    assert_eq!(extra.use_network, Some(false));
    assert_eq!(extra.default_background_color.as_deref(), Some("0xEEEEEE"));
    assert_eq!(extra.default_frame_rate.as_deref(), Some("30"));
    assert_eq!(
        extra.default_size,
        Some(("800".to_string(), "600".to_string()))
    );
    assert_eq!(
        extra.default_script_limits,
        Some(("2000".to_string(), "90".to_string()))
    );
    assert_eq!(
        extra.frames,
        vec![
            FrameEntry {
                label: "extra".to_string(),
                classes: vec!["com.example.One".to_string(), "com.example.Two".to_string()],
            },
            FrameEntry {
                label: "bare".to_string(),
                classes: Vec::new(),
            },
        ]
    );
}

#[test]
fn movie_sections_absent_stay_unset() {
    let extra = config::parse_extra_config(&["<flex-config/>"]);
    assert!(extra.use_network.is_none());
    assert!(extra.default_background_color.is_none());
    assert!(extra.default_size.is_none());
    assert!(extra.default_script_limits.is_none());
    assert!(extra.default_frame_rate.is_none());
    assert!(extra.frames.is_empty());
}

#[test]
fn movie_scalars_last_wins_frames_append() {
    let second = "<flex-config><use-network>true</use-network>\
            <frames><frame><label>later</label></frame></frames></flex-config>";
    let extra = config::parse_extra_config(&[MOVIE_CONFIG_SNIPPET, second]);
    assert_eq!(extra.use_network, Some(true));
    assert_eq!(extra.frames.len(), 3);
    assert_eq!(extra.frames[2].label, "later");
    // Incomplete blocks do not clobber earlier complete ones.
    let partial = "<flex-config><default-size><width>1</width></default-size></flex-config>";
    let extra = config::parse_extra_config(&[MOVIE_CONFIG_SNIPPET, partial]);
    assert_eq!(
        extra.default_size,
        Some(("800".to_string(), "600".to_string()))
    );
}

#[test]
fn namespaces_group_multiple_manifests_per_block() {
    let text = "<flex-config><compiler><namespaces>\
            <namespace><uri>library://a</uri><manifest>one.xml</manifest>\
            <manifest>two.xml</manifest></namespace>\
            <namespace><uri>library://b</uri><manifest>b.xml</manifest></namespace>\
            </namespaces></compiler></flex-config>";
    let grouped = config::parse_namespaces_grouped(text);
    assert_eq!(grouped.len(), 2);
    assert_eq!(grouped[0].manifests, vec!["one.xml", "two.xml"]);
    // Flattened legacy shape carries one pair per manifest.
    let flat: usize = config::parse_namespaces_grouped(text)
        .iter()
        .map(|grouped| grouped.manifests.len())
        .sum();
    assert_eq!(flat, 3);
}

#[test]
fn namespace_errors_match_reference_text() {
    assert_eq!(
        validate::namespace_cli_errors(&["onlyOneArg".to_string()]),
        vec![
            "command line: Error: the 'namespace' configuration variable requires at least one manifest file to be specified"
        ]
    );
    assert!(validate::namespace_cli_errors(&["u,a.xml".to_string()]).is_empty());
    let (merged, errors) = validate::accumulate_namespaces(
        &[
            "<flex-config><namespace><uri>u</uri><manifest>a.xml</manifest></namespace></flex-config>",
        ],
        &["u,b.xml".to_string(), "bad".to_string()],
    );
    assert_eq!(
        merged,
        vec![(
            "u".to_string(),
            vec!["a.xml".to_string(), "b.xml".to_string()]
        )]
    );
    assert_eq!(errors.len(), 1);
    let cfg_errs = validate::namespace_config_errors(
        "<flex-config><namespace><uri>u</uri></namespace></flex-config>",
    );
    assert_eq!(cfg_errs.len(), 1);
}

#[test]
fn frames_strict_is_label_first_with_tocolon() {
    let entry = validate::parse_frame_cli_strict("extra,com.example.One").expect("entry");
    assert_eq!(entry.label, "extra");
    assert_eq!(entry.classes, vec!["com.example:One"]);
    let err = validate::parse_frame_cli_strict("onlylabel").unwrap_err();
    assert_eq!(
        err,
        "command line: Error: 'frames.frame' must have a label and at least one classname specified"
    );
    let (frames, errors) = validate::parse_frames_strict(&[
        "<flex-config><frames><frame><label>ok</label><className>a.B</className></frame>\
             <frame><label>bare</label></frame></frames></flex-config>",
    ]);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].classes, vec!["a:B"]);
    assert_eq!(errors.len(), 1);
    assert_eq!(validate::to_colon_class("a.B"), "a:B");
}

#[test]
fn rsl_cli_validation_matches_reference() {
    assert!(validate::validate_rsl_cli(&["libs/a.swc,http://x/a.swf".to_string()]).is_empty());
    assert_eq!(
        validate::validate_rsl_cli(&["only.swc".to_string()]).len(),
        1
    );
    assert_eq!(
        validate::validate_rsl_cli(&["libs/a.swc,".to_string()]).len(),
        1
    );
    assert_eq!(
        validate::validate_rsl_cli(&["only.swc".to_string()])[0],
        "command line: Error: configuration variable 'runtime-shared-library-path' requires a value for 'rsl-url'"
    );
}

#[test]
fn dynamic_rsl_plan_marks_signed_and_static_off() {
    let entries = vec![RslEntry {
        swc: "libs/a.swc".to_string(),
        urls: vec!["a.swf".to_string(), "b.swz".to_string()],
    }];
    assert!(validate::plan_dynamic_rsls(&entries, true).is_empty());
    let plan = validate::plan_dynamic_rsls(&entries, false);
    assert_eq!(plan.len(), 2);
    assert!(!plan[0].signed);
    assert!(plan[1].signed);
    assert!(!plan[0].digest_present);
    assert!(env::is_append_flag("+flexlib=/x"));
    assert!(!env::is_append_flag("-flexlib=/x"));
    assert_eq!(
        env::default_theme_for_flexlib("/sdk"),
        "/sdk/themes/Spark/spark.css"
    );
    assert!(!env::resolve_flexlib_effective(None).is_empty());
}
