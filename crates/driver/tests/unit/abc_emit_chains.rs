//! `PlayerglobalChains.library_member_return` walks: direct
//! interfaces, base interfaces, class-declared returns, implemented
//! interfaces, and superclass chains.

/// `library_member_return` walks: direct interfaces, base interfaces,
/// class-declared returns, implemented interfaces, and superclass
/// chains (harvested member-return tables).
#[test]
fn library_member_return_walks_classes_and_interfaces() {
    use ash_abc_emit::emitter::ClassChainSource;
    use ash_resolve::abc_emit::PlayerglobalChains;
    use std::collections::HashMap;

    let iface =
        |members: &[&str], bases: &[&str], returns: &[(&str, &str)]| ash_swc::LibraryInterface {
            members: members
                .iter()
                .map(std::string::ToString::to_string)
                .collect(),
            bases: bases.iter().map(std::string::ToString::to_string).collect(),
            returns: returns
                .iter()
                .map(|(m, r)| (m.to_string(), r.to_string()))
                .collect(),
        };
    let chains = PlayerglobalChains::new(HashMap::from([
        ("demo.Sub".to_string(), "demo.Base".to_string()),
        ("demo.Base".to_string(), "Object".to_string()),
    ]))
    .with_interfaces(HashMap::from([
        (
            "flash.events.IEventDispatcher".to_string(),
            iface(
                &["hasEventListener"],
                &[],
                &[("hasEventListener", "Boolean")],
            ),
        ),
        (
            "demo.IBase".to_string(),
            iface(&["greet"], &[], &[("greet", "String")]),
        ),
        ("demo.IChild".to_string(), iface(&[], &["demo.IBase"], &[])),
    ]))
    .with_member_data(
        HashMap::from([
            (
                "flash.events.EventDispatcher".to_string(),
                HashMap::from([("dispatchEvent".to_string(), "Boolean".to_string())]),
            ),
            (
                "demo.Base".to_string(),
                HashMap::from([("ping".to_string(), "int".to_string())]),
            ),
        ]),
        HashMap::from([
            (
                "flash.events.EventDispatcher".to_string(),
                vec!["flash.events.IEventDispatcher".to_string()],
            ),
            ("demo.Sub".to_string(), vec!["demo.IChild".to_string()]),
        ]),
    );
    let ret = |dotted: &str, member: &str| chains.library_member_return(dotted, member);
    assert_eq!(
        ret("flash.events.IEventDispatcher", "hasEventListener").as_deref(),
        Some("Boolean"),
        "direct interface"
    );
    assert_eq!(
        ret("flash.events.EventDispatcher", "hasEventListener").as_deref(),
        Some("Boolean"),
        "class via implemented interface"
    );
    assert_eq!(
        ret("flash.events.EventDispatcher", "dispatchEvent").as_deref(),
        Some("Boolean"),
        "class-declared return"
    );
    assert_eq!(
        ret("demo.Sub", "ping").as_deref(),
        Some("int"),
        "via superclass chain"
    );
    assert_eq!(
        ret("demo.Sub", "greet").as_deref(),
        Some("String"),
        "via implemented interface base"
    );
    assert_eq!(ret("demo.Sub", "missing"), None, "unknown member");
}
