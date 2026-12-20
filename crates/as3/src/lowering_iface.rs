//! Interface-base expansion for the lowering catalog
//! (`implementsInterface` on `InterfaceInfo`). Split from
//! `lowering` for the 400-line layout.

use crate::ast::ClassDef;
use std::collections::HashMap;

/// Flatten in-program interface inheritance into `interfaces`:
/// each listed interface that is defined in this program
/// contributes its own bases, transitively. Mirrors Java
/// `Info.implementsInterface` (Info.java:301-335), which recurses
/// through direct interfaces (`extendsInterface` /
/// `implementsInterface` on `InterfaceInfo`) — e.g. implementing
/// `IDisp extends flash.events.IEventDispatcher` already
/// implements `IEventDispatcher` for the Bindable gate.
pub(crate) fn expand_interface_bases(
    interfaces: &mut Vec<String>,
    by_name: &HashMap<&str, &ClassDef>,
) {
    let mut queue: Vec<String> = interfaces.clone();
    let mut cursor = 0;
    while cursor < queue.len() {
        let iface = queue[cursor].clone();
        cursor += 1;
        let short = iface.rsplit('.').next().unwrap_or(&iface);
        let Some(def) = by_name.get(iface.as_str()).or_else(|| by_name.get(short)) else {
            continue;
        };
        for base in &def.interfaces {
            if !interfaces.contains(base) {
                interfaces.push(base.clone());
                queue.push(base.clone());
            }
        }
    }
}
