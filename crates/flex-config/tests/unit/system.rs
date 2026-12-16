//! JVM system-property token fallback behavior (layout: tests/unit).

use flex_config::{TokenContext, expand_tokens, system_property, system_property_from_options};

#[test]
fn jvm_options_override_derived_properties() {
    let options = "-Duser.home=/injected/home -Duser.dir=/injected/dir -Duser.dir=/last";
    assert_eq!(
        system_property_from_options(options, "user.home").as_deref(),
        Some("/injected/home")
    );
    assert_eq!(
        system_property_from_options(options, "user.dir").as_deref(),
        Some("/last")
    );
    assert_eq!(system_property_from_options(options, "home"), None);
}

#[test]
fn derived_values_are_substantive_not_presence_markers() {
    for name in ["user.dir", "user.home", "java.home", "os.name", "os.arch"] {
        let value = system_property(name).unwrap_or_else(|| panic!("{name} must resolve"));
        assert!(!value.is_empty(), "{name} must not be an empty marker");
    }
    let cwd = std::env::current_dir()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert_eq!(system_property("user.dir").as_deref(), Some(cwd.as_str()));
    let home = std::env::var("HOME").expect("HOME on this host");
    assert_eq!(system_property("user.home").as_deref(), Some(home.as_str()));
    let ctx = TokenContext::new("/sdk/frameworks", "flex");
    assert_eq!(
        expand_tokens("${user.dir}/Hello.as", &ctx),
        format!("{cwd}/Hello.as")
    );
}
