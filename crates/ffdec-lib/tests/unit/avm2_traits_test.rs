// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-40 tests: Traits list adapter and
//! TraitType classification.

use abc::structured::Trait;
use ffdec_lib::flash::abc::types::traits::Traits;
use ffdec_lib::flash::abc::types::traits::trait_type::TraitType;

fn trait_with(kind: u8) -> Trait {
    Trait {
        name: 3,
        kind,
        slot_or_disp: 0,
        type_or_target: 0,
        value: 0,
        value_kind: 0,
        metadata: None,
    }
}

#[test]
fn trait_type_classification() {
    // Slot -> Var, const -> Const, method/getter/setter -> Method.
    assert_eq!(
        TraitType::get_type_for_trait(&trait_with(0x00)),
        Some(TraitType::Var)
    );
    assert_eq!(
        TraitType::get_type_for_trait(&trait_with(0x06)),
        Some(TraitType::Const)
    );
    assert_eq!(
        TraitType::get_type_for_trait(&trait_with(0x01)),
        Some(TraitType::Method)
    );
    assert_eq!(
        TraitType::get_type_for_trait(&trait_with(0x02)),
        Some(TraitType::Method)
    );
    assert_eq!(
        TraitType::get_type_for_trait(&trait_with(0x03)),
        Some(TraitType::Method)
    );
    // Modifier bits do not affect the tag.
    assert_eq!(
        TraitType::get_type_for_trait(&trait_with(0x10 | 0x06)),
        Some(TraitType::Const)
    );
    // Class/function/unknown: Java null.
    assert_eq!(TraitType::get_type_for_trait(&trait_with(0x04)), None);
    assert_eq!(TraitType::get_type_for_trait(&trait_with(0x05)), None);
    assert_eq!(TraitType::get_type_for_trait(&trait_with(0x0f)), None);
}

#[test]
fn traits_list_add_and_to_string() {
    let mut traits = Traits::new();
    assert!(traits.is_empty());
    let mut first = trait_with(0x01);
    first.name = 3;
    first.metadata = Some(vec![1, 2]);
    let mut second = trait_with(0x06);
    second.name = 5;
    assert_eq!(traits.add_trait(first), 0);
    assert_eq!(traits.add_trait(second), 1);
    assert_eq!(traits.len(), 2);
    assert!(!traits.is_empty());
    // Missing metadata renders [] (documented deviation).
    assert_eq!(
        traits.to_string(),
        "name_index=3 kind=1 metadata=[1,2]\r\nname_index=5 kind=6 metadata=[]"
    );
    assert_eq!(Traits::with_capacity(4).len(), 0);
}
