// SPDX-License-Identifier: LGPL-3.0-or-later
//! Static-evaluation defaults of `GraphTargetItem`
//! (Java `getResultAsBoolean`/`getResultAsString`,
//! GraphTargetItem.java:751-762).

use crate::graph::graph_target_item::GraphTargetItem;

/// Java `getResultAsBoolean` default
/// (GraphTargetItem.java:760-762).
#[must_use]
pub fn result_as_boolean<T: GraphTargetItem + ?Sized>(item: &T) -> bool {
    item.get_result().is_some_and(|value| value.to_boolean())
}

/// Java `getResultAsString` default
/// (GraphTargetItem.java:751-753): `EcmaScript.toString`
/// of the result (`null` result -> `"null"`).
#[must_use]
pub fn result_as_string<T: GraphTargetItem + ?Sized>(item: &T) -> String {
    item.get_result()
        .map_or_else(|| "null".to_string(), |value| value.to_string_value())
}
