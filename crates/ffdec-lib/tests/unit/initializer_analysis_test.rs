// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-88 tests: collection converter
//! recognition + name helpers over hand-built IR
//! statements. The bytecode end-to-end tests
//! live in `initializer_analysis_e2e_test`.

use std::rc::Rc;

use abc::constant_pool::{ConstantPool, Multiname};
use abc::structured::Abc;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::xfl::component_collection::ComponentCollectionResult;
use ffdec_lib::flash::xfl::component_definition::ComponentParameter;
use ffdec_lib::flash::xfl::initializer_analysis::{instance_name, item_name, qualified_name};
use ffdec_lib::ir::{BinOp, Expr, ExprKind, Lit, ObjectPair, Stmt, UnOp};

fn member(
    base: Option<ffdec_lib::ir::ExprRef>,
    eval_name: Option<&str>,
    name: Option<ffdec_lib::ir::ExprRef>,
) -> ffdec_lib::ir::ExprRef {
    Expr::new(ExprKind::Member {
        base,
        display: Rc::from(eval_name.unwrap_or("")),
        dot: false,
        null_cond: false,
        eval_name: eval_name.map(Rc::from),
        ty: None,
        call_type: None,
        name,
        namespace: None,
    })
}

fn local(reg: i32) -> ffdec_lib::ir::ExprRef {
    Expr::new(ExprKind::Local {
        reg,
        computed: None,
        ty: None,
        declared_ty: None,
    })
}

fn string_expr(text: &str) -> ffdec_lib::ir::ExprRef {
    Expr::new(ExprKind::Lit(Lit::Str(Rc::from(text))))
}

fn name_pool() -> Rc<Abc> {
    // strings: 1=fl.data 2=DataProvider 3=enabled
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"fl.data".to_vec(),
            b"DataProvider".to_vec(),
            b"enabled".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 1, name: 3 },
        ],
    };
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![],
        bodies: vec![],
    })
}

#[test]
fn name_helpers() {
    let abc = name_pool();
    let pool = Avm2ConstantPool::new(abc.clone());
    assert_eq!(qualified_name(&pool, 1), "fl.data.DataProvider");
    // Runtime string name wins over resolved name.
    let with_string_name = member(None, Some("ignored"), Some(string_expr("enabled")));
    assert_eq!(item_name(&with_string_name), Some("enabled".to_string()));
    let resolved = member(None, Some("enabled"), None);
    assert_eq!(item_name(&resolved), Some("enabled".to_string()));
    assert_eq!(item_name(&local(1)), None);
    // this.<name>
    let get = member(
        Some(Expr::new(ExprKind::This {
            display: Rc::from("this"),
            class_last: None,
            basic_object: false,
            ty: None,
        })),
        Some("comp"),
        None,
    );
    assert_eq!(instance_name(&get), Some("comp".to_string()));
    let not_this = member(Some(local(0)), Some("comp"), None);
    assert_eq!(instance_name(&not_this), None);
}

fn pair(name: &str, value: ffdec_lib::ir::ExprRef) -> ObjectPair {
    ObjectPair {
        name: string_expr(name),
        name_paren: false,
        value,
    }
}

fn ls(reg: i32, value: ffdec_lib::ir::ExprRef) -> Stmt {
    Stmt::AssignLocal {
        reg,
        value: Some(value),
        compound_op: None,
        compound_value: None,
        ty: None,
        hide_value: false,
        declared: true,
    }
}

fn construct_prop(display: &str, eval_name: &str) -> ffdec_lib::ir::ExprRef {
    let callee = Expr::new(ExprKind::Member {
        base: None,
        display: Rc::from(display),
        dot: false,
        null_cond: false,
        eval_name: Some(Rc::from(eval_name)),
        ty: None,
        call_type: None,
        name: None,
        namespace: None,
    });
    Expr::new(ExprKind::New {
        callee,
        args: Vec::new(),
    })
}

#[test]
#[expect(clippy::too_many_lines, reason = "hand-built item fixture")]
fn collection_read_and_serialize() {
    // Multinames: 1=DataProvider 2=SimpleCollectionItem
    // 3=length 4=addItem (plain indexes; names unresolved
    // locally — propertyName checks use item_name for the
    // "length"/"addItem" displays via resolved names).
    let abc = Rc::new(Abc {
        pool: ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![
                b"".to_vec(),
                b"fl.data".to_vec(),
                b"DataProvider".to_vec(),
                b"SimpleCollectionItem".to_vec(),
            ],
            namespaces: vec![(0, 0), (22, 1)],
            ns_sets: vec![vec![0]],
            multinames: vec![
                Multiname::QName { ns: 0, name: 0 },
                Multiname::QName { ns: 1, name: 2 },
                Multiname::QName { ns: 1, name: 3 },
            ],
        },
        ..name_pool().as_ref().clone()
    });
    let pool = Avm2ConstantPool::new(abc);
    let provider_new = construct_prop("fl.data::DataProvider", "DataProvider");
    let row1 = Expr::new(ExprKind::ObjectLit(vec![
        pair("label", string_expr("One")),
        pair("data", Expr::new(ExprKind::Lit(Lit::Number(1.5)))),
    ]));
    let row2 = Expr::new(ExprKind::ObjectLit(vec![
        pair("label", string_expr("Two")),
        pair("data", string_expr("x")),
    ]));
    let items: Vec<Stmt> = vec![
        ls(1, provider_new),
        ls(2, Expr::new(ExprKind::ArrayLit(vec![row1, row2]))),
        ls(
            3,
            Expr::new(ExprKind::Lit(Lit::Int(0, Rc::from("0"), false))),
        ),
        Stmt::While {
            cond: vec![Expr::new(ExprKind::Binary {
                op: BinOp::Lt,
                left: local(3),
                right: member(Some(local(2)), Some("length"), None),
                coerce_left: None,
                coerce_right: None,
            })],
            body: vec![
                ls(
                    4,
                    construct_prop("fl.data::SimpleCollectionItem", "SimpleCollectionItem"),
                ),
                ls(5, member(Some(local(2)), None, Some(local(3)))),
                Stmt::ForIn {
                    each: false,
                    expr: Expr::new(ExprKind::Binary {
                        op: BinOp::In,
                        left: local(6),
                        right: local(5),
                        coerce_left: None,
                        coerce_right: None,
                    }),
                    body: vec![Stmt::Expr(Expr::new(ExprKind::Assign {
                        target: member(Some(local(4)), None, Some(local(6))),
                        value: Some(member(Some(local(5)), None, Some(local(6)))),
                        compound: None,
                        ty: None,
                        declared_ty: None,
                        init_property: false,
                    }))],
                    label: None,
                    loop_id: 0,
                },
                Stmt::Expr(Expr::new(ExprKind::Call {
                    callee: member(Some(local(1)), Some("addItem"), None),
                    args: vec![local(4)],
                    receiver: None,
                })),
                Stmt::Expr(Expr::new(ExprKind::Unary {
                    op: UnOp::PostInc,
                    operand: local(3),
                    ty: None,
                })),
            ],
            label: None,
            line: 0,
            loop_id: 0,
        },
        Stmt::Expr(Expr::new(ExprKind::Assign {
            target: member(Some(string_expr("target")), None, None),
            value: Some(local(1)),
            compound: None,
            ty: None,
            declared_ty: None,
            init_property: false,
        })),
    ];
    let result =
        ComponentCollectionResult::read(&pool, &items, 0).expect("collection loop recognized");
    assert_eq!(
        result.provider_class.as_deref(),
        Some("fl.data.DataProvider")
    );
    assert_eq!(
        result.item_class.as_deref(),
        Some("fl.data.SimpleCollectionItem")
    );
    assert_eq!(result.rows.len(), 2);
    let schema = ComponentParameter {
        id: "dataProvider".to_string(),
        parameter_type: "Collection".to_string(),
        default_value: "fl.data.DataProvider, fl.data.SimpleCollectionItem, item, 0, 0".to_string(),
        attributes: std::collections::BTreeMap::new(),
    };
    assert_eq!(
        result.serialize(&schema).as_deref(),
        Some(
            "fl.data.DataProvider, fl.data.SimpleCollectionItem, item, 2, \
             label, 5, , , data, 5, , , 2, One, 1.5, Two, x"
        )
    );
    // Out-of-range start and wrong schema type decline.
    assert!(ComponentCollectionResult::read(&pool, &items, 1).is_none());
    let wrong_schema = ComponentParameter {
        parameter_type: "String".to_string(),
        ..schema.clone()
    };
    assert_eq!(result.serialize(&wrong_schema), None);
}
