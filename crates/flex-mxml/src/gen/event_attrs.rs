//! Attribute classification table: explicit event names first (the
//! `type.getEvent` stand-in), then the property path. Split out of
//! `manifest.rs` for the layout line cap.

// Attribute classification: explicit event table, then property
// assignment. This ports the Java resolution order in
// `DeclarationHandler.invoke` (event first via
// `type.getEvent(localPart)`, then property / effect / style /
// dynamic): with no type table yet, `EVENT_ATTRS` membership stands in
// for `type.getEvent`, and every other attribute falls through to the
// `TextParser` type-directed property path (`value_expr` here).
// A paren-based `looks_like_code` fallback used to live here; it
// misclassified plain strings like `text="(ex. 123 Main Street)"` as
// handler bodies, so it was removed — never guess from the value.

/// Common Flex event names seen on MXML tags. Membership here is the
/// `type.getEvent(localPart)` stand-in: only these become
/// `addEventListener`. Everything else is a property assignment.
pub const EVENT_ATTRS: &[&str] = &[
    "click",
    "doubleClick",
    "change",
    "valueCommit",
    "itemClick",
    "itemDoubleClick",
    "creationComplete",
    "initialize",
    "preinitialize",
    "applicationComplete",
    "addedToStage",
    "removedFromStage",
    "show",
    "hide",
    "focusIn",
    "focusOut",
    "keyDown",
    "keyUp",
    "mouseDown",
    "mouseUp",
    "mouseOver",
    "mouseOut",
    "mouseMove",
    "dataChange",
    "updateComplete",
    "open",
    "close",
    "scroll",
    "resize",
    "move",
    "stateChange",
    "currentStateChange",
    "enterState",
    "exitState",
];
