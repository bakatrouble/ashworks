//! Merge helpers for harvested member maps (first entry per
//! member/class wins, mirroring catalog precedence).

use std::collections::HashMap;
use std::hash::BuildHasher;

use super::member_data::{MemberInfoMap, insert_library_member};

/// Merge `other` member info into `map` (first entry per member wins).
pub fn merge_member_info_maps(map: &mut MemberInfoMap, other: MemberInfoMap) {
    for (dotted, members) in other {
        for (member, info) in members {
            insert_library_member(map, &dotted, member, &info);
        }
    }
}

/// Merge `other` interface-base edges into `map` (first entry per
/// interface wins).
pub fn merge_interface_base_maps<S: BuildHasher>(
    map: &mut HashMap<String, Vec<String>, S>,
    other: HashMap<String, Vec<String>, S>,
) {
    for (dotted, bases) in other {
        map.entry(dotted).or_insert(bases);
    }
}

/// Merge `other` member returns into `map` (first entry per member wins).
pub fn merge_member_return_maps<S: BuildHasher + Default>(
    map: &mut HashMap<String, HashMap<String, String, S>, S>,
    other: HashMap<String, HashMap<String, String, S>, S>,
) {
    for (dotted, members) in other {
        let entry = map
            .entry(dotted)
            .or_insert_with(|| HashMap::with_hasher(S::default()));
        for (member, ret) in members {
            entry.entry(member).or_insert(ret);
        }
    }
}

/// Merge `other` implements edges into `map` (first entry per class wins).
pub fn merge_implements_maps<S: BuildHasher>(
    map: &mut HashMap<String, Vec<String>, S>,
    other: HashMap<String, Vec<String>, S>,
) {
    for (dotted, ifaces) in other {
        map.entry(dotted).or_insert(ifaces);
    }
}
