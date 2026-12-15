//! Java probe adaptations (as3type slice): a parsed class carrying
//! `[Bindable]` + `[HostComponent]`, a qualified superclass and
//! interface, typed vars, an accessor pair and a `Vector.<String>`
//! parameter method, exercised through the lowering, the
//! `TypeAnalyzer`-analogue class infos, the Bindable first pass and
//! `HostComponentExtension` — the Rust stand-ins for the Java
//! `NodeMagic`/`As3Class`/`TypeAnalyzer` reflection surface
//! (`NodeMagic.java:81-131,542-610,652-712`,
//! `As3Class.java:296-330`, `HostComponentExtension.java:75-106`).
//! Divergent arms (constructor renaming, dropped method metadata and
//! parameters, short-name info keys, unresolvable-interface punts)
//! are recorded in `docs/workflow/probe-adaptation.md`, not asserted.

use flex_as3::ast::{Member, Program, Visibility};
use flex_as3::binding::first_pass as bindable_first_pass;
use flex_as3::host_component::HostComponentExtension;
use flex_as3::lowering::{build_class_infos, lower_typed};
use flex_as3::passes::{Extension, Level};

const SRC: &str = r#"package probe {
  [Bindable]
  [HostComponent("spark.components.Button")]
  public class DeepProbe extends flash.display.Sprite implements flash.events.IEventDispatcher {
    public var field:String;
    private var hidden:int;
    public function DeepProbe(a:int, b:String) { hidden = a; }
    public function get prop():int { return hidden; }
    public function set prop(v:int):void { hidden = v; }
    public function method(x:Vector.<String>):void {}
    [Bindable(event="change")]
    public function annotated():String { return field; }
  }
}"#;

fn lowered() -> Program {
    let program = asc_frontend::parser::parse(SRC).expect("fixture parses");
    lower_typed(&program, SRC)
}

#[test]
fn lowered_class_shape_matches_node_magic_reflection() {
    // `NodeMagic.getPackageName` / `getClassName` (`NodeMagic.java:652-712`:
    // package dotted form, qualified `probe:DeepProbe` colon form) and
    // `getMetaData` (`:258-265`: both class metadata nodes, in order).
    let mini = lowered();
    assert_eq!(mini.classes.len(), 1);
    let class = &mini.classes[0];
    assert_eq!(class.package, "probe");
    assert_eq!(class.name, "DeepProbe");
    assert_eq!(
        format!("{}:{}", class.package, class.name),
        "probe:DeepProbe"
    );
    // `As3Class.getSuperTypeName` / `getInterfaceNames`
    // (`As3Class.java:301-331`).
    assert_eq!(class.super_class.as_deref(), Some("flash.display.Sprite"));
    assert_eq!(class.interfaces, vec!["flash.events.IEventDispatcher"]);
    assert!(
        class.attrs.iter().any(|a| a == "public"),
        "{:?}",
        class.attrs
    );
    let meta_ids: Vec<&str> = class.metadata.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(meta_ids, vec!["Bindable", "HostComponent"]);
    let host = class
        .metadata
        .iter()
        .find(|m| m.id == "HostComponent")
        .expect("HostComponent metadata");
    assert_eq!(host.positional, vec!["spark.components.Button"]);
    // Member census (`NodeMagic.getFunctionName` / `getVariableName`,
    // `:81-92,615-627`): two vars, the accessor pair and both methods.
    // The constructor lowers as `fn ctor` in the mini AST (Java keeps
    // the class name) — recorded as a gap, not asserted here.
    let names = class.member_names();
    for want in [
        "var field",
        "var hidden",
        "get prop",
        "set prop",
        "fn method",
        "fn annotated",
    ] {
        assert!(
            names.iter().any(|m| m == want),
            "missing {want} in {names:?}"
        );
    }
}

#[test]
fn variable_and_accessor_kinds_types_visibility() {
    // `NodeMagic.getVariableTypeName` (`:105-131`) and the
    // getter/setter kind tokens (`functionIsGetter/Setter`, `:542-553`):
    // the pair lands in distinct member kinds carrying the property
    // type (`int` for both halves); plain methods are neither.
    let mini = lowered();
    let class = &mini.classes[0];
    let var = |name: &str| {
        class
            .members
            .iter()
            .find_map(|m| match m {
                Member::Var(v) if v.name == name => Some(v),
                _ => None,
            })
            .unwrap_or_else(|| panic!("var {name}"))
    };
    let field = var("field");
    assert_eq!(field.ty, "String");
    assert_eq!(field.vis, Visibility::Public);
    let hidden = var("hidden");
    assert_eq!(hidden.ty, "int");
    assert_eq!(hidden.vis, Visibility::Private);

    let getter = class
        .members
        .iter()
        .find_map(|m| match m {
            Member::Getter(g) if g.name == "prop" => Some(g),
            _ => None,
        })
        .expect("getter prop");
    assert_eq!(getter.ty, "int");
    let setter = class
        .members
        .iter()
        .find_map(|m| match m {
            Member::Setter(s) if s.name == "prop" => Some(s),
            _ => None,
        })
        .expect("setter prop");
    assert_eq!(setter.ty, "int");
    // `method` / `annotated` are plain functions, not accessors.
    for name in ["method", "annotated"] {
        assert!(
            class.members.iter().any(|m| matches!(
                m,
                Member::Method(d) if d.name == name
            )),
            "plain method {name}"
        );
        let is_accessor = |m: &Member| match m {
            Member::Getter(g) => g.name == name,
            Member::Setter(s) => s.name == name,
            Member::Var(_) | Member::Method(_) => false,
        };
        assert!(!class.members.iter().any(is_accessor));
    }
}

#[test]
fn class_infos_split_member_kinds_and_interfaces() {
    // `TypeAnalyzer.analyzeClass` / `ClassInfo` reflection
    // (`TypeAnalyzer.java:170-225`, `Info.java:158-219`): getters,
    // setters and functions are separate censuses; the declared
    // interface is visible to `implementsInterface`
    // (`As3Class.java:371-408`).
    let mini = lowered();
    let infos = build_class_infos(&mini);
    let info = infos.get("DeepProbe").expect("DeepProbe info");
    assert!(info.implements("flash.events.IEventDispatcher"));
    assert!(info.defines_getter("prop"));
    assert!(info.defines_setter("prop"));
    assert!(info.defines_function("method"));
    assert!(info.defines_function("annotated"));
    assert!(!info.defines_getter("method"));
    assert!(!info.defines_function("prop"));
}

#[test]
fn bindable_first_pass_registers_public_var_and_pair_only() {
    // Class-level `[Bindable]` (`BindableFirstPassEvaluator` via
    // `TypeAnalyzer.analyzeClass`): public vars and getter/setter
    // pairs register; the private var does not.
    let mini = lowered();
    let (plan, diags) = bindable_first_pass(&mini);
    assert!(diags.iter().all(|d| d.level != Level::Error), "{diags:?}");
    let info = plan.get("DeepProbe").expect("bindable info");
    let field = info
        .accessors
        .iter()
        .find(|a| a.name == "field")
        .expect("field accessor");
    assert!(!field.is_getter_setter);
    assert_eq!(field.ty, "String");
    let prop = info
        .accessors
        .iter()
        .find(|a| a.name == "prop")
        .expect("prop accessor");
    assert!(prop.is_getter_setter);
    assert_eq!(prop.ty, "int");
    assert!(
        !info.accessors.iter().any(|a| a.name == "hidden"),
        "private var must not register: {:?}",
        info.accessors
    );
}

#[test]
fn host_component_parse1_parse2_injects_bindable_var() {
    // `HostComponentExtension.parse1` adds the `flash.events`
    // IEventDispatcher inheritance dependency (`:75-89`); `parse2`
    // injects a public `[Bindable]` `hostComponent` var of the
    // metadata's single value when the class does not declare one
    // (`:91-106,138-227`). The host type is external here (not in
    // this program): Java's `generate` errors
    // `HostComponentClassNotFound`; the Rust pass stays silent
    // open-world — recorded as a gap, so no generate arm is asserted.
    let mut mini = lowered();
    let types = build_class_infos(&mini);
    let mut ext = HostComponentExtension::new(false);
    assert!(ext.parse1(&mut mini, &types).is_empty());
    assert_eq!(
        ext.host_types.get("DeepProbe").map(String::as_str),
        Some("spark.components.Button")
    );
    assert!(
        ext.dependencies
            .contains(&"flash.events:IEventDispatcher".to_string()),
        "{:?}",
        ext.dependencies
    );
    assert!(ext.parse2(&mut mini, &types).is_empty());
    let class = &mini.classes[0];
    let injected = class
        .members
        .iter()
        .find_map(|m| match m {
            Member::Var(v) if v.name == "hostComponent" => Some(v),
            _ => None,
        })
        .expect("injected hostComponent var");
    assert_eq!(injected.ty, "spark.components.Button");
    assert_eq!(injected.vis, Visibility::Public);
    assert!(injected.metadata.iter().any(|m| m.id == "Bindable"));
    assert_eq!(
        injected.decl,
        "[Bindable]\npublic var hostComponent:spark.components.Button;"
    );
    assert_eq!(
        ext.injected,
        vec![(
            "DeepProbe".to_string(),
            "hostComponent".to_string(),
            "spark.components.Button".to_string()
        )]
    );
}
