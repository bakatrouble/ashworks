//! Java probe adaptations for `compres-genext-probe`:
//! `GenerativeClassInfo` accessor registration (`addAccessorVariable`,
//! `addAccessorFunction`, `hasAccessor`, `mangledName`,
//! `AccessorInfo.getAttributes`, `GetterSetterInfo` positions,
//! `getImports`) mapped onto the Rust `Bindable`/`Managed` first
//! passes (`GenerativeClassInfo.java:60-250,380-430`).

use flex_as3::ast::{
    ClassDef, GetterDef, Member, Metadata, Program, SetterDef, VarDef, Visibility,
};
use flex_as3::binding::{BindableInfo, first_pass as bindable_first_pass};
use flex_as3::managed::{ManagedMode, first_pass as managed_first_pass};
use flex_as3::passes::Level;

fn var(name: &str, ty: &str, is_static: bool) -> VarDef {
    VarDef {
        name: name.into(),
        ty: ty.into(),
        is_static,
        vis: Visibility::Public,
        is_const: false,
        metadata: vec![],
        initializer: None,
        decl: String::new(),
    }
}

fn pair(name: &str, ty: &str, is_static: bool) -> Vec<Member> {
    vec![
        Member::Getter(GetterDef {
            name: name.into(),
            ty: ty.into(),
            is_static,
            vis: Visibility::Public,
            metadata: vec![],
            decl: String::new(),
        }),
        Member::Setter(SetterDef {
            name: name.into(),
            ty: ty.into(),
            is_static,
            vis: Visibility::Public,
            metadata: vec![],
            decl: String::new(),
        }),
    ]
}

fn probe_program(marker: &str, members: Vec<Member>) -> Program {
    Program {
        classes: vec![ClassDef {
            name: "GI".into(),
            package: "probe".into(),
            attrs: vec![],
            super_class: None,
            metadata: vec![Metadata::plain(marker)],
            interfaces: vec![],
            imports: vec![],
            members,
            bindings: vec![],
        }],
    }
}

#[test]
fn mangled_name_uses_java_hash_abs_prefix() {
    // Backing names are "_" + Math.abs(Java String.hashCode(name))
    // + property name (`GenerativeClassInfo.mangledPrefix`,
    // `GenerativeClassInfo.java:450`). Known vectors pin the exact
    // Java algorithm: the empty name hashes to 0, and
    // "polygenelubricants" is the `Integer.MIN_VALUE` hashCode, for
    // which Java `Math.abs` returns the value itself (negative).
    assert_eq!(BindableInfo::backing("a"), "_97a");
    assert_eq!(BindableInfo::backing("prop"), "_3449699prop");
    assert_eq!(BindableInfo::backing(""), "_0");
    assert_eq!(BindableInfo::backing("hidden"), "_1217487446hidden");
    assert_eq!(
        BindableInfo::backing("polygenelubricants"),
        "_-2147483648polygenelubricants"
    );
    // Determinism: repeated calls agree, and the shape is always
    // "_<digits><name>" with a non-empty digit run (the MIN_VALUE
    // vector above is the one Java exception, with its '-').
    for name in ["a", "prop", "hidden", "uid", "title", "x1"] {
        let backing = BindableInfo::backing(name);
        assert_eq!(backing, BindableInfo::backing(name), "stable for {name}");
        let digits: String = backing[1..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        assert!(!digits.is_empty(), "digit prefix for {name}: {backing}");
        assert!(backing.ends_with(name), "suffix preserved: {backing}");
        assert_eq!(&backing[1 + digits.len()..], name);
    }
    // Uniqueness within a class: distinct property names never share
    // a backing name (the suffix alone guarantees this), and no
    // backing name equals its property name.
    let names = ["a", "b", "prop", "hidden", "uid", "title", "label", "v"];
    let backings: std::collections::HashSet<String> =
        names.iter().map(|n| BindableInfo::backing(n)).collect();
    assert_eq!(backings.len(), names.len(), "backings must be unique");
    for name in names {
        assert_ne!(BindableInfo::backing(name), name);
    }
}

#[test]
fn bindable_first_pass_registers_static_vars_and_pair() {
    // The probe class shape: static vars `a`/`v` (var `v` is
    // `Vector.<mx.controls.Button>`, explicit in Java) plus a static
    // getter/setter pair `prop` over the `hidden` var. Class-level
    // `[Bindable]` registers all public vars and the pair; static
    // accessors set `isStatic` and require the static dispatcher
    // (`GenerativeClassInfo.addAccessorVariable:76-82` static arm,
    // `addAccessorFunction:98-115`).
    let mut members = vec![
        Member::Var(var("a", "mx.controls.Button", true)),
        Member::Var(var("v", "Vector.<mx.controls.Button>", true)),
        Member::Var(var("hidden", "String", true)),
    ];
    members.extend(pair("prop", "String", true));
    let program = probe_program("Bindable", members);
    let (plan, diags) = bindable_first_pass(&program);
    assert!(diags.iter().all(|d| d.level != Level::Error), "{diags:?}");
    let info = plan.get("GI").expect("bindable info for GI");
    let by_name = |name: &str| {
        info.accessors
            .iter()
            .find(|a| a.name == name)
            .unwrap_or_else(|| panic!("accessor {name} registered"))
    };
    let a = by_name("a");
    assert!(a.is_static);
    assert!(!a.is_getter_setter);
    assert_eq!(a.ty, "mx.controls.Button");
    assert_eq!(a.backing_name, BindableInfo::backing("a"));
    let v = by_name("v");
    assert!(v.is_static);
    assert_eq!(v.ty, "Vector.<mx.controls.Button>");
    assert_eq!(v.backing_name, BindableInfo::backing("v"));
    let prop = by_name("prop");
    assert!(prop.is_static);
    assert!(prop.is_getter_setter);
    assert_eq!(prop.ty, "String");
    assert_eq!(prop.backing_name, BindableInfo::backing("prop"));
    assert!(info.requires_static_dispatcher);
}

#[test]
fn managed_first_pass_registers_public_var_and_pair() {
    // `ManagedClassInfo` shares the `GenerativeClassInfo` accessor
    // map: a public var registers as a non-function accessor, a
    // getter/setter pair as one function accessor whose backing is
    // the hash-mangled name. Static/non-public members are filtered
    // by the evaluator (`canManage`), unlike the probe's direct
    // `addAccessorVariable` calls — recorded in probe-adaptation.md.
    let mut members = vec![Member::Var(var("title", "String", false))];
    members.extend(pair("label", "String", false));
    let program = probe_program("Managed", members);
    let (plan, diags) = managed_first_pass(&program, None);
    assert!(diags.iter().all(|d| d.level != Level::Error), "{diags:?}");
    let info = plan.get("GI").expect("managed info for GI");
    let title = info
        .accessors
        .iter()
        .find(|a| a.name == "title")
        .expect("title accessor");
    assert!(!title.is_getter_setter);
    assert_eq!(title.ty, "String");
    assert_eq!(title.mode, ManagedMode::Hier);
    assert!(!title.is_transient);
    assert_eq!(title.backing_name, BindableInfo::backing("title"));
    let label = info
        .accessors
        .iter()
        .find(|a| a.name == "label")
        .expect("label accessor");
    assert!(label.is_getter_setter);
    assert!(label.definition_is_getter);
    assert_eq!(label.backing_name, BindableInfo::backing("label"));
}
