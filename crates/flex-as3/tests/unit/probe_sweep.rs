//! Java probe adaptations for `sweep-as3-probe` (the
//! `flex2.compiler.as3.binding.ClassInfo` half) and the
//! `StyleEvaluator`/`ManagedExtension` arms of
//! `sweep-exceptions-probe`/`sweep-misc-probe`:
//! `ClassInfo.addVariable`/`definesVariable`
//! (`ClassInfo.java:57-66,190-213`), `getSkinParts(true)` inheritance
//! merge (`ClassInfo.java:132-175`), `MetaData.getValue(String)` /
//! `getValueMap` key-only lookup (`MetaData.java:78-110`) and
//! `StyleExtension` type-dependency colon form
//! (`StyleEvaluator.java:28-60` via `StyleExtension`).
//!
//! Already covered elsewhere and not repeated: getter/setter/function
//! kind split (`probe_as3type::class_infos_split_member_kinds_and_interfaces`),
//! `[SkinPart]` accessor synthesis (`host_skin` tests), metadata
//! scraping value lookup hits (`metadata` tests) and the
//! `[Style]` missing-name / must-annotate-a-class / conflict
//! diagnostics (`style` tests). The reflect `MetaData` indexed API
//! and the `ClassInfo` name/imports/variables surface have no Rust
//! counterparts — recorded in `docs/workflow/probe-adaptation.md`.

use flex_as3::ast::{ClassDef, Member, Metadata, Program, VarDef, Visibility};
use flex_as3::lowering::build_class_infos;
use flex_as3::passes::Extension;
use flex_as3::style::StyleExtension;
use std::collections::HashMap;

fn var(name: &str, metadata: Vec<Metadata>) -> Member {
    Member::Var(VarDef {
        name: name.into(),
        ty: "*".into(),
        is_static: false,
        vis: Visibility::Public,
        is_const: false,
        metadata,
        initializer: None,
        decl: String::new(),
    })
}

fn skin_part_meta(required: bool) -> Metadata {
    Metadata {
        id: "SkinPart".into(),
        args: vec![("required".into(), required.to_string())],
        positional: vec![],
    }
}

fn class(name: &str, super_class: Option<&str>, members: Vec<Member>) -> ClassDef {
    ClassDef {
        name: name.into(),
        package: "com.example".into(),
        attrs: vec![],
        super_class: super_class.map(str::to_string),
        metadata: vec![],
        interfaces: vec![],
        imports: vec![],
        members,
        bindings: vec![],
    }
}

#[test]
fn metadata_value_lookup_is_key_only() {
    // `MetaData.getValue(String)` walks `KeyValuePair` entries only
    // (`MetaData.java:78-91`): a keyless positional value never
    // matches, and `getValueMap()` holds exactly the keyed pairs
    // (`MetaData.java:109-124`). The Rust `Metadata` splits the two
    // shapes into `args`/`positional`; `value()` mirrors the
    // key-only walk.
    let meta = Metadata {
        id: "Bindable".into(),
        args: vec![("key".into(), "val".into())],
        positional: vec!["plain".into()],
    };
    assert_eq!(meta.value("key"), Some("val"));
    assert_eq!(meta.value("absent"), None);
    assert_eq!(meta.value("plain"), None);
    assert_eq!(meta.args.len(), 1);
}

#[test]
fn var_records_as_method_not_accessor_kind() {
    // `Info` kind census (`Info.java:158-219`) behind
    // `ClassInfo.definesVariable` (`ClassInfo.java:190-213`): a var
    // registers in the plain member census, never as a getter,
    // setter or function. (Java keeps a dedicated variable list;
    // the Rust `ClassInfo` has none — see the gap ledger.)
    let program = Program {
        classes: vec![class("Widget", None, vec![var("count", vec![])])],
    };
    let infos = build_class_infos(&program);
    let info = infos.get("Widget").expect("Widget info");
    assert!(info.defines_method("count"), "{info:?}");
    assert!(!info.defines_getter("count"));
    assert!(!info.defines_setter("count"));
    assert!(!info.defines_function("count"));
}

#[test]
fn skin_parts_merge_inherited_with_required_flags() {
    // `ClassInfo.getSkinParts(Boolean.TRUE)`
    // (`ClassInfo.java:140-175`): own parts plus base-class parts.
    // The Rust analogue is `build_class_infos` filling
    // `ClassInfo.skin_parts` via `collect_inherited`; the
    // `required` flag mirrors `addSkinPart(name, required)`
    // (`ClassInfo.java:68-77`) through `[SkinPart(required=…)]`.
    let program = Program {
        classes: vec![
            class(
                "Base",
                None,
                vec![var("iconDisplay", vec![skin_part_meta(false)])],
            ),
            class(
                "Widget",
                Some("Base"),
                vec![var("labelDisplay", vec![skin_part_meta(true)])],
            ),
        ],
    };
    let infos = build_class_infos(&program);
    let info = infos.get("Widget").expect("Widget info");
    let by_name: HashMap<&str, bool> = info
        .skin_parts
        .iter()
        .map(|part| (part.name.as_str(), part.required))
        .collect();
    assert_eq!(by_name.get("labelDisplay"), Some(&true), "{by_name:?}");
    assert_eq!(by_name.get("iconDisplay"), Some(&false), "{by_name:?}");
}

#[test]
fn style_type_dependency_uses_colon_form() {
    // `StyleExtension` adds the `type=` value as a `MultiName`
    // dependency in colon form (`NameFormatter.toColon`); the
    // registered decl keeps the authored dotted type. The existing
    // `style` tests cover the dotless `uint` case only.
    let mut style_class = class("Widget", None, vec![]);
    style_class.metadata = vec![Metadata {
        id: "Style".into(),
        args: vec![
            ("name".into(), "skinColor".into()),
            ("type".into(), "mx.core.Color".into()),
        ],
        positional: vec![],
    }];
    let mut program = Program {
        classes: vec![style_class],
    };
    let mut ext = StyleExtension::new();
    let diags = ext.parse1(&mut program, &HashMap::new());
    assert!(diags.is_empty(), "{diags:?}");
    assert_eq!(ext.registry.styles.len(), 1);
    assert_eq!(
        ext.registry.styles[0].type_name.as_deref(),
        Some("mx.core.Color")
    );
    assert!(
        ext.type_deps.contains(&"mx.core:Color".to_string()),
        "{:?}",
        ext.type_deps
    );
}
