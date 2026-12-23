//! `ash_as3::codegen` declaration builders (public API only).

use ash_as3::ast::Visibility;
use ash_as3::codegen::*;

fn parses_as_member(decl: &str) {
    let src = format!("package __R {{ class __C {{ {decl} }} }}");
    ash_asc_parser::parser::parse(&src)
        .unwrap_or_else(|e| panic!("decl does not parse: {decl}\n{e}"));
}

#[test]
fn dispatcher_decls_parse() {
    parses_as_member(&dispatcher_var(false));
    parses_as_member(&dispatcher_var(true));
    parses_as_member(&static_dispatcher_getter());
    for decl in dispatcher_methods(false) {
        parses_as_member(&decl);
    }
    for decl in dispatcher_methods(true) {
        parses_as_member(&decl);
    }
}

#[test]
fn bindable_accessor_decls_parse() {
    parses_as_member(&bindable_getter(
        "title",
        "String",
        "_title",
        false,
        Visibility::Public,
        "T",
    ));
    parses_as_member(&bindable_setter(
        "title",
        "String",
        "_title",
        false,
        Visibility::Public,
        "T",
        false,
    ));
    parses_as_member(&bindable_getter(
        "count",
        "int",
        "_count",
        true,
        Visibility::Public,
        "T",
    ));
    parses_as_member(&bindable_setter(
        "count",
        "int",
        "_count",
        true,
        Visibility::Public,
        "T",
        true,
    ));
    // Static shapes read/write through the class name; function
    // setters carry the synthesized Bindable metadata.
    let sget = bindable_getter("count", "int", "_count", true, Visibility::Public, "T");
    assert!(sget.contains("return T._count;"), "{sget}");
    let sset = bindable_setter(
        "count",
        "int",
        "_count",
        true,
        Visibility::Public,
        "T",
        false,
    );
    assert!(sset.contains("T.staticEventDispatcher"), "{sset}");
    assert!(sset.contains("createUpdateEvent(T,"), "{sset}");
    let fset = bindable_setter("w", "int", "_119w", false, Visibility::Public, "T", true);
    assert!(fset.contains("this.w"), "{fset}");
    assert!(fset.contains("this._119w = value"), "{fset}");
    assert!(
        fset.starts_with("[Bindable(event=\"propertyChange\")]"),
        "{fset}"
    );
}

#[test]
fn bindable_accessor_visibility_shapes() {
    // Template `attributeString`: generated accessors carry the
    // original visibility keyword (public shapes unchanged).
    let prot = bindable_getter(
        "title",
        "String",
        "_2556802313title",
        false,
        Visibility::Protected,
        "T",
    );
    assert!(prot.contains("protected function get title()"), "{prot}");
    parses_as_member(&prot);
    let int_static = bindable_setter(
        "count",
        "int",
        "_count",
        true,
        Visibility::Internal,
        "T",
        false,
    );
    assert!(
        int_static.contains("internal static function set count("),
        "{int_static}"
    );
    parses_as_member(&int_static);
    let prv = bindable_getter(
        "secret",
        "String",
        "_secret",
        false,
        Visibility::Private,
        "T",
    );
    assert!(prv.contains("private function get secret()"), "{prv}");
    parses_as_member(&prv);
    // Public shape: same member (metadata, signature, body) as the
    // pre-visibility codegen; spelling is the AST printer's
    // canonical multiline form.
    let pub_get = bindable_getter("title", "String", "_title", false, Visibility::Public, "T");
    assert!(
        pub_get.starts_with("[Bindable(event=\"propertyChange\")]"),
        "{pub_get}"
    );
    assert!(
        pub_get.contains("public function get title():String"),
        "{pub_get}"
    );
    assert!(pub_get.contains("return this._title;"), "{pub_get}");
}

#[test]
fn misc_decls_parse() {
    parses_as_member(&host_component_var("com.example.Foo"));
    parses_as_member(&skin_parts_var("labelDisplay: true"));
    parses_as_member(&skin_parts_getter());
    parses_as_member(&managed_getter(
        "name",
        "String",
        "_name",
        ash_as3::managed::ManagedMode::Hier,
        false,
    ));
    parses_as_member(&managed_getter(
        "child",
        "Object",
        "_child",
        ash_as3::managed::ManagedMode::Assoc,
        true,
    ));
    parses_as_member(&managed_setter("manager", "Employee", "_manager"));
    parses_as_member(&managed_uid_getter("_1556604621uid", "public", true));
    parses_as_member(&managed_uid_setter("_1556604621uid", "public"));
    parses_as_member(&managed_uid_override_getter(
        "_1556604621uid",
        "override public",
    ));
    parses_as_member(&managed_uid_override_setter(
        "_1556604621uid",
        "override public",
    ));
    parses_as_member(&managed_dispatcher_var());
    for decl in managed_dispatcher_methods() {
        parses_as_member(&decl);
    }
    for decl in managed_internal_vars() {
        parses_as_member(&decl);
    }
    // Template shapes: associative getter passes the trailing
    // `false`, setter uses the 4-arg setProperty with bare backing.
    let assoc = managed_getter(
        "child",
        "Object",
        "_child",
        ash_as3::managed::ManagedMode::Assoc,
        false,
    );
    assert!(assoc.contains("currentValue, false"), "{assoc}");
    assert!(
        assoc.starts_with("[Bindable(event=\"propertyChange\")]"),
        "{assoc}"
    );
    let setter = managed_setter("manager", "Employee", "_manager");
    assert!(setter.contains("oldValue, _manager"), "{setter}");
    parses_as_member(&embed_ctor("App_icon"));
}

#[test]
fn setup_util_source_parses() {
    let plans = vec![ash_as3::databinding::BindingPlan {
        binding_id: 0,
        source: "user.name".into(),
        steps: vec![
            ash_as3::databinding::WatcherLink::Property("user".into()),
            ash_as3::databinding::WatcherLink::Property("name".into()),
        ],
        commit_events: vec!["propertyChange".into()],
    }];
    let src = setup_util_source("com.example", "Doc_watcherSetupUtil", &plans);
    ash_asc_parser::parser::parse(&src).expect("setup util parses");
}

#[test]
fn generated_bodies_carry_real_dispatch() {
    let setter = bindable_setter(
        "title",
        "String",
        "_title",
        false,
        Visibility::Public,
        "T",
        false,
    );
    assert!(setter.contains("oldValue"), "{setter}");
    assert!(setter.contains("PropertyChangeEvent"), "{setter}");
    let managed = managed_setter("manager", "Employee", "_manager");
    assert!(managed.contains("Managed.setProperty"), "{managed}");
    assert!(managed.contains("oldValue"), "{managed}");
}
