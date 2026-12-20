//! Synthetic `ComponentInfo` for the event-type unit test: `text` is a
//! writable `String`, `click` carries `flash.events.MouseEvent`
//! (`TypeTable.EventListHelper`).

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};

/// Synthetic type table: `text` is a writable `String`, `click` a
/// `MouseEvent` (`TypeTable.EventListHelper`).
#[derive(Debug)]
pub(crate) struct LabelModel;

impl ComponentModel for LabelModel {
    fn class_exists(&self, q: &str) -> bool {
        q == "spark.components.Label"
    }
    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        if q != "spark.components.Label" {
            return None;
        }
        let mut info = ComponentInfo::default();
        info.properties.insert(
            "text".into(),
            PropertyInfo {
                type_name: Some("String".into()),
                writable: true,
                ..Default::default()
            },
        );
        info.event_types
            .insert("click".into(), "flash.events.MouseEvent".into());
        Some(info)
    }
}
