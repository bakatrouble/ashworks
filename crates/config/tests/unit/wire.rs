//! End-to-end compat resolution owned by `flex-config` (`compat::wire`).

use flex_config::compat::wire::{
    bundle_class_name, resolve_frames, resolve_namespaces, resolve_rsls,
};

#[test]
fn namespaces_accumulate_config_plus_cli_in_order() {
    let config = "<flex-config><namespaces>\
        <namespace><uri>library://a</uri><manifest>one.xml</manifest>\
        <manifest>two.xml</manifest></namespace>\
        <namespace><uri>library://b</uri><manifest>b.xml</manifest></namespace>\
        </namespaces></flex-config>";
    let cli = vec!["library://a,three.xml".to_string()];
    let (table, errors) = resolve_namespaces(&[config], &cli);
    assert!(errors.is_empty());
    let uris: Vec<&String> = table.iter().map(|(uri, _)| uri).collect();
    assert_eq!(uris, vec!["library://a", "library://b"]);
    assert_eq!(table.manifest_count(), 4);
    assert_eq!(
        table.manifests_for("library://a").unwrap(),
        &[
            "one.xml".to_string(),
            "two.xml".to_string(),
            "three.xml".to_string()
        ]
    );
}

#[test]
fn namespace_errors_match_reference_lines() {
    let config = "<flex-config><namespace><uri>u</uri></namespace></flex-config>";
    let (_, errors) = resolve_namespaces(&[config], &[]);
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].to_reference_line(),
        "flex-config.xml: Error: the 'namespace' configuration variable requires at least one manifest file to be specified"
    );
    let (_, errors) = resolve_namespaces(&[], &["onlyOneArg".to_string()]);
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].to_reference_line(),
        "command line: Error: the 'namespace' configuration variable requires at least one manifest file to be specified"
    );
}

#[test]
fn frames_are_label_first_with_tocolon() {
    let config = "<flex-config><frames>\
        <frame><label>extra</label><className>com.example.One</className>\
        <classname>mx.controls:Button</classname></frame></frames></flex-config>";
    let cli = vec!["second,com.example.Two".to_string()];
    let (frames, errors) = resolve_frames(&[config], &cli);
    assert!(errors.is_empty());
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].label, "extra");
    assert_eq!(
        frames[0].classes,
        vec!["com.example:One", "mx.controls:Button"]
    );
    assert_eq!(frames[1].label, "second");
    assert_eq!(frames[1].classes, vec!["com.example:Two"]);
}

#[test]
fn frame_errors_match_reference_lines() {
    let config = "<flex-config><frames><frame><label>lonely</label></frame></frames></flex-config>";
    let (_, errors) = resolve_frames(&[config], &[]);
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].to_reference_line(),
        "flex-config.xml: Error: 'frames.frame' must have a label and at least one classname specified"
    );
    let (_, errors) = resolve_frames(&[], &["onlylabel".to_string()]);
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].to_reference_line(),
        "command line: Error: 'frames.frame' must have a label and at least one classname specified"
    );
}

#[test]
fn rsl_groups_pair_urls_and_policies() {
    let config = "<flex-config><runtime-shared-library-path>\
        <path-element>libs/a.swc</path-element>\
        <rsl-url>a.swf</rsl-url><rsl-url>b.swz</rsl-url>\
        <policy-file-url>p.xml</policy-file-url>\
        </runtime-shared-library-path></flex-config>";
    let cli = vec!["libs/b.swc,c.swf,d.swf".to_string()];
    let (groups, errors) = resolve_rsls(&[config], &cli);
    assert!(errors.is_empty());
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].swc, "libs/a.swc");
    assert_eq!(groups[0].urls, vec!["a.swf", "b.swz"]);
    // Trailing policy padded with "" (Java parity).
    assert_eq!(groups[0].policy_urls, vec!["p.xml", ""]);
    assert_eq!(
        groups[0].to_arg_list(),
        vec!["libs/a.swc", "a.swf", "p.xml", "b.swz", ""]
    );
    // CLI values are failover chains (no policy URLs on the CLI spelling).
    assert_eq!(groups[1].urls, vec!["c.swf", "d.swf"]);
    assert_eq!(groups[1].policy_urls, vec!["", ""]);
}

#[test]
fn rsl_errors_match_reference_lines() {
    let (_, errors) = resolve_rsls(&[], &["only.swc".to_string()]);
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].to_reference_line(),
        "command line: Error: configuration variable 'runtime-shared-library-path' requires a value for 'rsl-url'"
    );
    // Empty RSL URL is MissingArgument too.
    let (_, errors) = resolve_rsls(&[], &["a.swc,".to_string()]);
    assert_eq!(errors.len(), 1);
    // `;`-separated groups: one bad group fails, the good one survives.
    let (groups, errors) = resolve_rsls(&[], &["good.swc,g.swf;bad.swc,".to_string()]);
    assert_eq!(groups.len(), 1);
    assert_eq!(errors.len(), 1);
}

#[test]
fn bundle_class_naming_matches_i18n_utils() {
    assert_eq!(bundle_class_name("en_US", "core"), "en_US$core_properties");
}
