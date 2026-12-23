// SPDX-License-Identifier: LGPL-3.0-or-later
//! Generated class/trait tables parsed from FFDec's
//! `flash/action/as2/as2_classes.txt` resource by the
//! same rules as `ActionScript2Classes.initClasses`
//! (trim lines, split on single spaces, `class` /
//! `extends` / `static` markers). Traits are stored
//! sorted by name (Java `TreeMap`), duplicates
//! overwritten by later entries. Do not edit by hand;
//! regenerate from the Java resource.

/// One builtin-class trait row (Java `Method`/`Variable`
/// constructor arguments, minus the class name).
#[derive(Debug, Clone)]
pub enum TraitData {
    /// Function trait (Java `new Method(isStatic, name,
    /// returnType, clsName)`).
    Method {
        /// Whether static.
        is_static: bool,
        /// Trait name.
        name: &'static str,
        /// Return type.
        return_type: &'static str,
    },
    /// Variable trait (Java `new Variable(isStatic, name,
    /// type, clsName)`).
    Variable {
        /// Whether static.
        is_static: bool,
        /// Trait name.
        name: &'static str,
        /// Declared type.
        type_: &'static str,
    },
}

impl TraitData {
    /// Trait name (Java map key).
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Method { name, .. } | Self::Variable { name, .. } => name,
        }
    }
}

/// Builtin classes with their traits (Java `classToTraits`).
pub const CLASS_TRAITS: &[(&str, &[TraitData])] = &[
    (
        "Accessibility",
        &[
            TraitData::Method {
                is_static: true,
                name: "isActive",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "updateProperties",
                return_type: "Void",
            },
        ],
    ),
    (
        "arguments",
        &[
            TraitData::Variable {
                is_static: false,
                name: "callee",
                type_: "Object",
            },
            TraitData::Variable {
                is_static: false,
                name: "caller",
                type_: "Object",
            },
            TraitData::Variable {
                is_static: false,
                name: "length",
                type_: "Number",
            },
        ],
    ),
    (
        "Array",
        &[
            TraitData::Variable {
                is_static: true,
                name: "CASEINSENSITIVE",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "DESCENDING",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "NUMERIC",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "RETURNINDEXEDARRAY",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "UNIQUESORT",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "concat",
                return_type: "Array",
            },
            TraitData::Method {
                is_static: false,
                name: "join",
                return_type: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "length",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "pop",
                return_type: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "push",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "reverse",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "shift",
                return_type: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "slice",
                return_type: "Array",
            },
            TraitData::Method {
                is_static: false,
                name: "sort",
                return_type: "Array",
            },
            TraitData::Method {
                is_static: false,
                name: "sortOn",
                return_type: "Array",
            },
            TraitData::Method {
                is_static: false,
                name: "splice",
                return_type: "Array",
            },
            TraitData::Method {
                is_static: false,
                name: "toString",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "unshift",
                return_type: "Number",
            },
        ],
    ),
    (
        "AsBroadcaster",
        &[
            TraitData::Variable {
                is_static: false,
                name: "_listeners",
                type_: "Array",
            },
            TraitData::Method {
                is_static: false,
                name: "addListener",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "broadcastMessage",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: true,
                name: "initialize",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "removeListener",
                return_type: "Boolean",
            },
        ],
    ),
    (
        "Boolean",
        &[
            TraitData::Method {
                is_static: false,
                name: "toString",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "valueOf",
                return_type: "Boolean",
            },
        ],
    ),
    (
        "Button",
        &[
            TraitData::Variable {
                is_static: false,
                name: "_alpha",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_focusrect",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "_height",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_name",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "_parent",
                type_: "MovieClip",
            },
            TraitData::Variable {
                is_static: false,
                name: "_quality",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "_rotation",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_soundbuftime",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_target",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "_url",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "_visible",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "_width",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_x",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_xmouse",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_xscale",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_y",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_ymouse",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_yscale",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "blendMode",
                type_: "Object",
            },
            TraitData::Variable {
                is_static: false,
                name: "cacheAsBitmap",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "enabled",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "filters",
                type_: "Array",
            },
            TraitData::Method {
                is_static: false,
                name: "getDepth",
                return_type: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "menu",
                type_: "ContextMenu",
            },
            TraitData::Variable {
                is_static: false,
                name: "scale9Grid",
                type_: "flash.geom.Rectangle",
            },
            TraitData::Variable {
                is_static: false,
                name: "tabEnabled",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "tabIndex",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "trackAsMenu",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "useHandCursor",
                type_: "Boolean",
            },
        ],
    ),
    (
        "Camera",
        &[
            TraitData::Variable {
                is_static: false,
                name: "activityLevel",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "bandwidth",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "currentFps",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "fps",
                type_: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "get",
                return_type: "Camera",
            },
            TraitData::Variable {
                is_static: false,
                name: "height",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "index",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "keyFrameInterval",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "loopback",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "motionLevel",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "motionTimeOut",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "muted",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "name",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "names",
                type_: "Array",
            },
            TraitData::Variable {
                is_static: false,
                name: "quality",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setKeyFrameInterval",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setLoopback",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setMode",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setMotionLevel",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setQuality",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "width",
                type_: "Number",
            },
        ],
    ),
    ("Color", &[]),
    (
        "ContextMenu",
        &[
            TraitData::Variable {
                is_static: false,
                name: "builtInItems",
                type_: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "copy",
                return_type: "ContextMenu",
            },
            TraitData::Variable {
                is_static: false,
                name: "customItems",
                type_: "Array",
            },
            TraitData::Method {
                is_static: false,
                name: "hideBuiltInItems",
                return_type: "Void",
            },
        ],
    ),
    (
        "ContextMenuItem",
        &[
            TraitData::Variable {
                is_static: false,
                name: "caption",
                type_: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "copy",
                return_type: "ContextMenuItem",
            },
            TraitData::Variable {
                is_static: false,
                name: "enabled",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "separatorBefore",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "visible",
                type_: "Boolean",
            },
        ],
    ),
    (
        "CustomActions",
        &[
            TraitData::Method {
                is_static: true,
                name: "get",
                return_type: "String",
            },
            TraitData::Method {
                is_static: true,
                name: "install",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "list",
                return_type: "Array",
            },
            TraitData::Method {
                is_static: true,
                name: "uninstall",
                return_type: "Boolean",
            },
        ],
    ),
    (
        "Date",
        &[
            TraitData::Method {
                is_static: true,
                name: "UTC",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getDate",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getDay",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getFullYear",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getHours",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getMilliseconds",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getMinutes",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getMonth",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getSeconds",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getTime",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getTimezoneOffset",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getUTCDate",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getUTCDay",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getUTCFullYear",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getUTCHours",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getUTCMilliseconds",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getUTCMinutes",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getUTCMonth",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getUTCSeconds",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getUTCYear",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getYear",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setDate",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setFullYear",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setHours",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setMilliseconds",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setMinutes",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setMonth",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setSeconds",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setTime",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setUTCDate",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setUTCFullYear",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setUTCHours",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setUTCMilliseconds",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setUTCMinutes",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setUTCMonth",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setUTCSeconds",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setYear",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "toString",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "valueOf",
                return_type: "Number",
            },
        ],
    ),
    (
        "Error",
        &[
            TraitData::Variable {
                is_static: false,
                name: "message",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "name",
                type_: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "toString",
                return_type: "String",
            },
        ],
    ),
    (
        "Function",
        &[
            TraitData::Method {
                is_static: false,
                name: "apply",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "call",
                return_type: "Object",
            },
        ],
    ),
    (
        "Key",
        &[
            TraitData::Variable {
                is_static: true,
                name: "BACKSPACE",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "CAPSLOCK",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "CONTROL",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "DELETEKEY",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "DOWN",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "END",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "ENTER",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "ESCAPE",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "HOME",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "INSERT",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "LEFT",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "PGDN",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "PGUP",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "RIGHT",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "SHIFT",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "SPACE",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "TAB",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "UP",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "_listeners",
                type_: "Array",
            },
            TraitData::Method {
                is_static: true,
                name: "addListener",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: true,
                name: "getAscii",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "getCode",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "isAccessible",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "isDown",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "isToggled",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "removeListener",
                return_type: "Boolean",
            },
        ],
    ),
    (
        "LoadVars",
        &[
            TraitData::Method {
                is_static: false,
                name: "addRequestHeader",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "contentType",
                type_: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "decode",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "getBytesLoaded",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getBytesTotal",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "load",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "loaded",
                type_: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "send",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "sendAndLoad",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "toString",
                return_type: "String",
            },
        ],
    ),
    (
        "LocalConnection",
        &[
            TraitData::Method {
                is_static: false,
                name: "close",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "connect",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "domain",
                return_type: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "isPerUser",
                type_: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "send",
                return_type: "Boolean",
            },
        ],
    ),
    (
        "Math",
        &[
            TraitData::Variable {
                is_static: true,
                name: "E",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "LN10",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "LN2",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "LOG10E",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "LOG2E",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "PI",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "SQRT1_2",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "SQRT2",
                type_: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "abs",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "acos",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "asin",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "atan",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "atan2",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "ceil",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "cos",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "exp",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "floor",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "log",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "max",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "min",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "pow",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "random",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "round",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "sin",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "sqrt",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "tan",
                return_type: "Number",
            },
        ],
    ),
    (
        "Microphone",
        &[
            TraitData::Variable {
                is_static: false,
                name: "activityLevel",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "codec",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "encodeQuality",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "framesPerPacket",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "gain",
                type_: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "get",
                return_type: "Microphone",
            },
            TraitData::Variable {
                is_static: false,
                name: "index",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "muted",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "name",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "names",
                type_: "Array",
            },
            TraitData::Variable {
                is_static: false,
                name: "rate",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setCodec",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setEncodeQuality",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setFramesPerPacket",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setGain",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setRate",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setSilenceLevel",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setUseEchoSuppression",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "silenceLevel",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "silenceTimeOut",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "useEchoSuppression",
                type_: "Boolean",
            },
        ],
    ),
    (
        "Mouse",
        &[
            TraitData::Method {
                is_static: true,
                name: "addListener",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: true,
                name: "hide",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "removeListener",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "show",
                return_type: "Number",
            },
        ],
    ),
    (
        "MovieClip",
        &[
            TraitData::Variable {
                is_static: false,
                name: "_alpha",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_currentframe",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_droptarget",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "_focusrect",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "_framesloaded",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_height",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_lockroot",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "_name",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "_parent",
                type_: "MovieClip",
            },
            TraitData::Variable {
                is_static: false,
                name: "_quality",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "_rotation",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_soundbuftime",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_target",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "_totalframes",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_url",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "_visible",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "_width",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_x",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_xmouse",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_xscale",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_y",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_ymouse",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_yscale",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "attachAudio",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "attachBitmap",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "attachMovie",
                return_type: "MovieClip",
            },
            TraitData::Method {
                is_static: false,
                name: "beginBitmapFill",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "beginFill",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "beginGradientFill",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "blendMode",
                type_: "Object",
            },
            TraitData::Variable {
                is_static: false,
                name: "cacheAsBitmap",
                type_: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "clear",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "createEmptyMovieClip",
                return_type: "MovieClip",
            },
            TraitData::Method {
                is_static: false,
                name: "createTextField",
                return_type: "TextField",
            },
            TraitData::Method {
                is_static: false,
                name: "curveTo",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "duplicateMovieClip",
                return_type: "MovieClip",
            },
            TraitData::Variable {
                is_static: false,
                name: "enabled",
                type_: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "endFill",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "filters",
                type_: "Array",
            },
            TraitData::Variable {
                is_static: false,
                name: "focusEnabled",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "forceSmoothing",
                type_: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "getBounds",
                return_type: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "getBytesLoaded",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getBytesTotal",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getDepth",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getInstanceAtDepth",
                return_type: "MovieClip",
            },
            TraitData::Method {
                is_static: false,
                name: "getNextHighestDepth",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getRect",
                return_type: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "getSWFVersion",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getTextSnapshot",
                return_type: "TextSnapshot",
            },
            TraitData::Method {
                is_static: false,
                name: "getURL",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "globalToLocal",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "gotoAndPlay",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "gotoAndStop",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "hitArea",
                type_: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "hitTest",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "lineGradientStyle",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "lineStyle",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "lineTo",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "loadMovie",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "loadVariables",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "localToGlobal",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "menu",
                type_: "ContextMenu",
            },
            TraitData::Method {
                is_static: false,
                name: "moveTo",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "nextFrame",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "opaqueBackground",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "play",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "prevFrame",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "removeMovieClip",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "scale9Grid",
                type_: "flash.geom.Rectangle",
            },
            TraitData::Variable {
                is_static: false,
                name: "scrollRect",
                type_: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "setMask",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "startDrag",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "stop",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "stopDrag",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "swapDepths",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "tabChildren",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "tabEnabled",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "tabIndex",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "trackAsMenu",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "transform",
                type_: "flash.geom.Transform",
            },
            TraitData::Method {
                is_static: false,
                name: "unloadMovie",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "useHandCursor",
                type_: "Boolean",
            },
        ],
    ),
    (
        "MovieClipLoader",
        &[
            TraitData::Method {
                is_static: false,
                name: "addListener",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "checkPolicyFile",
                type_: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "getProgress",
                return_type: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "loadClip",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "removeListener",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "unloadClip",
                return_type: "Boolean",
            },
        ],
    ),
    (
        "NetConnection",
        &[
            TraitData::Method {
                is_static: false,
                name: "call",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "close",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "connect",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "isConnected",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "protocol",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "uri",
                type_: "String",
            },
        ],
    ),
    (
        "NetStream",
        &[
            TraitData::Method {
                is_static: false,
                name: "attachAudio",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "attachVideo",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "bufferLength",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "bufferTime",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "bytesLoaded",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "bytesTotal",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "checkPolicyFile",
                type_: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "close",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "currentFps",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getInfo",
                return_type: "Object",
            },
            TraitData::Variable {
                is_static: false,
                name: "liveDelay",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "maxPauseBufferTime",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "pause",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "play",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "play2",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "publish",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "receiveAudio",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "receiveVideo",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "seek",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "send",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setBufferTime",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "time",
                type_: "Number",
            },
        ],
    ),
    (
        "Number",
        &[
            TraitData::Variable {
                is_static: true,
                name: "MAX_VALUE",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "MIN_VALUE",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "NEGATIVE_INFINITY",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "NaN",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "POSITIVE_INFINITY",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "toString",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "valueOf",
                return_type: "Number",
            },
        ],
    ),
    (
        "Object",
        &[
            TraitData::Variable {
                is_static: false,
                name: "__proto__",
                type_: "Object",
            },
            TraitData::Variable {
                is_static: false,
                name: "__resolve",
                type_: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "addProperty",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "constructor",
                type_: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "hasOwnProperty",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "isPropertyEnumerable",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "isPrototypeOf",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "prototype",
                type_: "Object",
            },
            TraitData::Method {
                is_static: true,
                name: "registerClass",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "toString",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "unwatch",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "valueOf",
                return_type: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "watch",
                return_type: "Boolean",
            },
        ],
    ),
    (
        "PrintJob",
        &[
            TraitData::Method {
                is_static: false,
                name: "addPage",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "orientation",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "pageHeight",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "pageWidth",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "paperHeight",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "paperWidth",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "send",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "start",
                return_type: "Boolean",
            },
        ],
    ),
    (
        "Selection",
        &[
            TraitData::Method {
                is_static: true,
                name: "addListener",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: true,
                name: "getBeginIndex",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "getCaretIndex",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "getEndIndex",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "getFocus",
                return_type: "String",
            },
            TraitData::Method {
                is_static: true,
                name: "removeListener",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "setFocus",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "setSelection",
                return_type: "Void",
            },
        ],
    ),
    (
        "SharedObject",
        &[
            TraitData::Method {
                is_static: false,
                name: "clear",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "close",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "connect",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "data",
                type_: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "flush",
                return_type: "Object",
            },
            TraitData::Method {
                is_static: true,
                name: "getLocal",
                return_type: "SharedObject",
            },
            TraitData::Method {
                is_static: true,
                name: "getRemote",
                return_type: "SharedObject",
            },
            TraitData::Method {
                is_static: false,
                name: "getSize",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "send",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setFps",
                return_type: "Boolean",
            },
        ],
    ),
    (
        "Sound",
        &[
            TraitData::Method {
                is_static: false,
                name: "attachSound",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "checkPolicyFile",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "duration",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getBytesLoaded",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getBytesTotal",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getPan",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getTransform",
                return_type: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "getVolume",
                return_type: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "id3",
                type_: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "loadSound",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "position",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setPan",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setTransform",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setVolume",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "start",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "stop",
                return_type: "Void",
            },
        ],
    ),
    (
        "Stage",
        &[
            TraitData::Method {
                is_static: true,
                name: "addListener",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: true,
                name: "align",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "displayState",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "fullScreenHeight",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "fullScreenSourceRect",
                type_: "flash.geom.Rectangle",
            },
            TraitData::Variable {
                is_static: true,
                name: "fullScreenWidth",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "height",
                type_: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "removeListener",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "scaleMode",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "showMenu",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "width",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "wmodeGPU",
                type_: "Boolean",
            },
        ],
    ),
    (
        "String",
        &[
            TraitData::Method {
                is_static: false,
                name: "charAt",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "charCodeAt",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "concat",
                return_type: "String",
            },
            TraitData::Method {
                is_static: true,
                name: "fromCharCode",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "indexOf",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "lastIndexOf",
                return_type: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "length",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "slice",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "split",
                return_type: "Array",
            },
            TraitData::Method {
                is_static: false,
                name: "substr",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "substring",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "toLowerCase",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "toString",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "toUpperCase",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "valueOf",
                return_type: "String",
            },
        ],
    ),
    (
        "System",
        &[
            TraitData::Variable {
                is_static: true,
                name: "exactSettings",
                type_: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "setClipboard",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: true,
                name: "showSettings",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: true,
                name: "useCodepage",
                type_: "Boolean",
            },
        ],
    ),
    (
        "TextField",
        &[
            TraitData::Variable {
                is_static: false,
                name: "_alpha",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_height",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_name",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "_parent",
                type_: "MovieClip",
            },
            TraitData::Variable {
                is_static: false,
                name: "_quality",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "_rotation",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_soundbuftime",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_target",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "_url",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "_visible",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "_width",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_x",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_xmouse",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_xscale",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_y",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_ymouse",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_yscale",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "addListener",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "antiAliasType",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "autoSize",
                type_: "Object",
            },
            TraitData::Variable {
                is_static: false,
                name: "background",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "backgroundColor",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "border",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "borderColor",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "bottomScroll",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "condenseWhite",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "embedFonts",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "filters",
                type_: "Array",
            },
            TraitData::Method {
                is_static: false,
                name: "getDepth",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "getFontList",
                return_type: "Array",
            },
            TraitData::Method {
                is_static: false,
                name: "getNewTextFormat",
                return_type: "TextFormat",
            },
            TraitData::Method {
                is_static: false,
                name: "getTextFormat",
                return_type: "TextFormat",
            },
            TraitData::Variable {
                is_static: false,
                name: "gridFitType",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "hscroll",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "html",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "htmlText",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "length",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "maxChars",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "maxhscroll",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "maxscroll",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "menu",
                type_: "ContextMenu",
            },
            TraitData::Variable {
                is_static: false,
                name: "mouseWheelEnabled",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "multiline",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "password",
                type_: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "removeListener",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "removeTextField",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "replaceSel",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "replaceText",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "restrict",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "scroll",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "selectable",
                type_: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "setNewTextFormat",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setTextFormat",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "sharpness",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "styleSheet",
                type_: "TextField.StyleSheet",
            },
            TraitData::Variable {
                is_static: false,
                name: "tabEnabled",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "tabIndex",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "text",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "textColor",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "textHeight",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "textWidth",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "thickness",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "type",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "variable",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "wordWrap",
                type_: "Boolean",
            },
        ],
    ),
    (
        "TextFormat",
        &[
            TraitData::Variable {
                is_static: false,
                name: "align",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "blockIndent",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "bold",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "bullet",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "color",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "font",
                type_: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "getTextExtent",
                return_type: "Object",
            },
            TraitData::Variable {
                is_static: false,
                name: "indent",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "italic",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "kerning",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "leading",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "leftMargin",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "letterSpacing",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "rightMargin",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "size",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "tabStops",
                type_: "Array",
            },
            TraitData::Variable {
                is_static: false,
                name: "target",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "underline",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "url",
                type_: "String",
            },
        ],
    ),
    (
        "TextSnapshot",
        &[
            TraitData::Method {
                is_static: false,
                name: "findText",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getCount",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getSelected",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "getSelectedText",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "getText",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "getTextRunInfo",
                return_type: "Array",
            },
            TraitData::Method {
                is_static: false,
                name: "hitTestTextNearPos",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setSelectColor",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setSelected",
                return_type: "Void",
            },
        ],
    ),
    (
        "Video",
        &[
            TraitData::Variable {
                is_static: false,
                name: "_alpha",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_height",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_name",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "_parent",
                type_: "MovieClip",
            },
            TraitData::Variable {
                is_static: false,
                name: "_rotation",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_visible",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "_width",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_x",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_xmouse",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_xscale",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_y",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_ymouse",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "_yscale",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "attachVideo",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "clear",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "deblocking",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "height",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "smoothing",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "width",
                type_: "Number",
            },
        ],
    ),
    (
        "XML",
        &[
            TraitData::Method {
                is_static: false,
                name: "addRequestHeader",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "contentType",
                type_: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "createElement",
                return_type: "XMLNode",
            },
            TraitData::Method {
                is_static: false,
                name: "createTextNode",
                return_type: "XMLNode",
            },
            TraitData::Variable {
                is_static: false,
                name: "docTypeDecl",
                type_: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "getBytesLoaded",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getBytesTotal",
                return_type: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "idMap",
                type_: "Object",
            },
            TraitData::Variable {
                is_static: false,
                name: "ignoreWhite",
                type_: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "load",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "loaded",
                type_: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "parseXML",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "send",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "sendAndLoad",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "status",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "xmlDecl",
                type_: "String",
            },
        ],
    ),
    (
        "XMLNode",
        &[
            TraitData::Method {
                is_static: false,
                name: "appendChild",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "attributes",
                type_: "Object",
            },
            TraitData::Variable {
                is_static: false,
                name: "childNodes",
                type_: "Array",
            },
            TraitData::Method {
                is_static: false,
                name: "cloneNode",
                return_type: "XMLNode",
            },
            TraitData::Variable {
                is_static: false,
                name: "firstChild",
                type_: "XMLNode",
            },
            TraitData::Method {
                is_static: false,
                name: "getNamespaceForPrefix",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "getPrefixForNamespace",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "hasChildNodes",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "insertBefore",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "lastChild",
                type_: "XMLNode",
            },
            TraitData::Variable {
                is_static: false,
                name: "localName",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "namespaceURI",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "nextSibling",
                type_: "XMLNode",
            },
            TraitData::Variable {
                is_static: false,
                name: "nodeName",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "nodeType",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "nodeValue",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "parentNode",
                type_: "XMLNode",
            },
            TraitData::Variable {
                is_static: false,
                name: "prefix",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "previousSibling",
                type_: "XMLNode",
            },
            TraitData::Method {
                is_static: false,
                name: "removeNode",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "toString",
                return_type: "String",
            },
        ],
    ),
    (
        "XMLSocket",
        &[
            TraitData::Method {
                is_static: false,
                name: "close",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "connect",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "send",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "timeout",
                type_: "Number",
            },
        ],
    ),
    (
        "XMLUI",
        &[
            TraitData::Method {
                is_static: true,
                name: "accept",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: true,
                name: "cancel",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: true,
                name: "get",
                return_type: "String",
            },
            TraitData::Method {
                is_static: true,
                name: "set",
                return_type: "Void",
            },
        ],
    ),
    (
        "flash.display.BitmapData",
        &[
            TraitData::Method {
                is_static: false,
                name: "applyFilter",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "clone",
                return_type: "flash.display.BitmapData",
            },
            TraitData::Method {
                is_static: false,
                name: "colorTransform",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "compare",
                return_type: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "copyChannel",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "copyPixels",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "dispose",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "draw",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "fillRect",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "floodFill",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "generateFilterRect",
                return_type: "flash.geom.Rectangle",
            },
            TraitData::Method {
                is_static: false,
                name: "getColorBoundsRect",
                return_type: "flash.geom.Rectangle",
            },
            TraitData::Method {
                is_static: false,
                name: "getPixel",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "getPixel32",
                return_type: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "height",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "hitTest",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "loadBitmap",
                return_type: "flash.display.BitmapData",
            },
            TraitData::Method {
                is_static: false,
                name: "merge",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "noise",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "paletteMap",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "perlinNoise",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "pixelDissolve",
                return_type: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "rectangle",
                type_: "flash.geom.Rectangle",
            },
            TraitData::Method {
                is_static: false,
                name: "scroll",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setPixel",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "setPixel32",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "threshold",
                return_type: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "transparent",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "width",
                type_: "Number",
            },
        ],
    ),
    (
        "flash.external.ExternalInterface",
        &[
            TraitData::Method {
                is_static: true,
                name: "addCallback",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "available",
                type_: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "call",
                return_type: "Object",
            },
        ],
    ),
    (
        "flash.filters.BevelFilter",
        &[
            TraitData::Variable {
                is_static: false,
                name: "angle",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "blurX",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "blurY",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "clone",
                return_type: "flash.filters.BevelFilter",
            },
            TraitData::Variable {
                is_static: false,
                name: "distance",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "highlightAlpha",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "highlightColor",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "knockout",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "quality",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "shadowAlpha",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "shadowColor",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "strength",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "type",
                type_: "String",
            },
        ],
    ),
    (
        "flash.filters.BitmapFilter",
        &[TraitData::Method {
            is_static: false,
            name: "clone",
            return_type: "flash.filters.BitmapFilter",
        }],
    ),
    (
        "flash.filters.BlurFilter",
        &[
            TraitData::Variable {
                is_static: false,
                name: "blurX",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "blurY",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "clone",
                return_type: "flash.filters.BlurFilter",
            },
            TraitData::Variable {
                is_static: false,
                name: "quality",
                type_: "Number",
            },
        ],
    ),
    (
        "flash.filters.ColorMatrixFilter",
        &[
            TraitData::Method {
                is_static: false,
                name: "clone",
                return_type: "flash.filters.ColorMatrixFilter",
            },
            TraitData::Variable {
                is_static: false,
                name: "matrix",
                type_: "Array",
            },
        ],
    ),
    (
        "flash.filters.ConvolutionFilter",
        &[
            TraitData::Variable {
                is_static: false,
                name: "alpha",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "bias",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "clamp",
                type_: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "clone",
                return_type: "flash.filters.ConvolutionFilter",
            },
            TraitData::Variable {
                is_static: false,
                name: "color",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "divisor",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "matrix",
                type_: "Array",
            },
            TraitData::Variable {
                is_static: false,
                name: "matrixX",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "matrixY",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "preserveAlpha",
                type_: "Boolean",
            },
        ],
    ),
    (
        "flash.filters.DisplacementMapFilter",
        &[
            TraitData::Variable {
                is_static: false,
                name: "alpha",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "clone",
                return_type: "flash.filters.DisplacementMapFilter",
            },
            TraitData::Variable {
                is_static: false,
                name: "color",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "componentX",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "componentY",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "mapBitmap",
                type_: "flash.display.BitmapData",
            },
            TraitData::Variable {
                is_static: false,
                name: "mapPoint",
                type_: "flash.geom.Point",
            },
            TraitData::Variable {
                is_static: false,
                name: "mode",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "scaleX",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "scaleY",
                type_: "Number",
            },
        ],
    ),
    (
        "flash.filters.DropShadowFilter",
        &[
            TraitData::Variable {
                is_static: false,
                name: "alpha",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "angle",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "blurX",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "blurY",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "clone",
                return_type: "flash.filters.DropShadowFilter",
            },
            TraitData::Variable {
                is_static: false,
                name: "color",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "distance",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "hideObject",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "inner",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "knockout",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "quality",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "strength",
                type_: "Number",
            },
        ],
    ),
    (
        "flash.filters.GlowFilter",
        &[
            TraitData::Variable {
                is_static: false,
                name: "alpha",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "blurX",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "blurY",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "clone",
                return_type: "flash.filters.GlowFilter",
            },
            TraitData::Variable {
                is_static: false,
                name: "color",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "inner",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "knockout",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "quality",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "strength",
                type_: "Number",
            },
        ],
    ),
    (
        "flash.filters.GradientBevelFilter",
        &[
            TraitData::Variable {
                is_static: false,
                name: "alphas",
                type_: "Array",
            },
            TraitData::Variable {
                is_static: false,
                name: "angle",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "blurX",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "blurY",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "clone",
                return_type: "flash.filters.GradientBevelFilter",
            },
            TraitData::Variable {
                is_static: false,
                name: "colors",
                type_: "Array",
            },
            TraitData::Variable {
                is_static: false,
                name: "distance",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "knockout",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "quality",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "ratios",
                type_: "Array",
            },
            TraitData::Variable {
                is_static: false,
                name: "strength",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "type",
                type_: "String",
            },
        ],
    ),
    (
        "flash.filters.GradientGlowFilter",
        &[
            TraitData::Variable {
                is_static: false,
                name: "alphas",
                type_: "Array",
            },
            TraitData::Variable {
                is_static: false,
                name: "angle",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "blurX",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "blurY",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "clone",
                return_type: "flash.filters.GradientGlowFilter",
            },
            TraitData::Variable {
                is_static: false,
                name: "colors",
                type_: "Array",
            },
            TraitData::Variable {
                is_static: false,
                name: "distance",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "knockout",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "quality",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "ratios",
                type_: "Array",
            },
            TraitData::Variable {
                is_static: false,
                name: "strength",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "type",
                type_: "String",
            },
        ],
    ),
    (
        "flash.geom.ColorTransform",
        &[
            TraitData::Variable {
                is_static: false,
                name: "alphaMultiplier",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "alphaOffset",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "blueMultiplier",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "blueOffset",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "concat",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "greenMultiplier",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "greenOffset",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "redMultiplier",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "redOffset",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "rgb",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "toString",
                return_type: "String",
            },
        ],
    ),
    (
        "flash.geom.Matrix",
        &[
            TraitData::Variable {
                is_static: false,
                name: "a",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "b",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "c",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "clone",
                return_type: "flash.geom.Matrix",
            },
            TraitData::Method {
                is_static: false,
                name: "concat",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "createBox",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "createGradientBox",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "d",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "deltaTransformPoint",
                return_type: "flash.geom.Point",
            },
            TraitData::Method {
                is_static: false,
                name: "identity",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "invert",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "rotate",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "scale",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "toString",
                return_type: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "transformPoint",
                return_type: "flash.geom.Point",
            },
            TraitData::Method {
                is_static: false,
                name: "translate",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "tx",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "ty",
                type_: "Number",
            },
        ],
    ),
    (
        "flash.geom.Point",
        &[
            TraitData::Method {
                is_static: false,
                name: "add",
                return_type: "flash.geom.Point",
            },
            TraitData::Method {
                is_static: false,
                name: "clone",
                return_type: "flash.geom.Point",
            },
            TraitData::Method {
                is_static: true,
                name: "distance",
                return_type: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "equals",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "interpolate",
                return_type: "flash.geom.Point",
            },
            TraitData::Variable {
                is_static: false,
                name: "length",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "normalize",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "offset",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: true,
                name: "polar",
                return_type: "flash.geom.Point",
            },
            TraitData::Method {
                is_static: false,
                name: "subtract",
                return_type: "flash.geom.Point",
            },
            TraitData::Method {
                is_static: false,
                name: "toString",
                return_type: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "x",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "y",
                type_: "Number",
            },
        ],
    ),
    (
        "flash.geom.Rectangle",
        &[
            TraitData::Variable {
                is_static: false,
                name: "bottom",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "bottomRight",
                type_: "flash.geom.Point",
            },
            TraitData::Method {
                is_static: false,
                name: "clone",
                return_type: "flash.geom.Rectangle",
            },
            TraitData::Method {
                is_static: false,
                name: "contains",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "containsPoint",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "containsRectangle",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "equals",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "height",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "inflate",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "inflatePoint",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "intersection",
                return_type: "flash.geom.Rectangle",
            },
            TraitData::Method {
                is_static: false,
                name: "intersects",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "isEmpty",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "left",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "offset",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "offsetPoint",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "right",
                type_: "Number",
            },
            TraitData::Method {
                is_static: false,
                name: "setEmpty",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "size",
                type_: "flash.geom.Point",
            },
            TraitData::Method {
                is_static: false,
                name: "toString",
                return_type: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "top",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "topLeft",
                type_: "flash.geom.Point",
            },
            TraitData::Method {
                is_static: false,
                name: "union",
                return_type: "flash.geom.Rectangle",
            },
            TraitData::Variable {
                is_static: false,
                name: "width",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "x",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "y",
                type_: "Number",
            },
        ],
    ),
    (
        "flash.geom.Transform",
        &[
            TraitData::Variable {
                is_static: false,
                name: "colorTransform",
                type_: "flash.geom.ColorTransform",
            },
            TraitData::Variable {
                is_static: false,
                name: "concatenatedColorTransform",
                type_: "flash.geom.ColorTransform",
            },
            TraitData::Variable {
                is_static: false,
                name: "concatenatedMatrix",
                type_: "flash.geom.Matrix",
            },
            TraitData::Variable {
                is_static: false,
                name: "matrix",
                type_: "flash.geom.Matrix",
            },
            TraitData::Variable {
                is_static: false,
                name: "pixelBounds",
                type_: "flash.geom.Rectangle",
            },
        ],
    ),
    (
        "flash.net.FileReference",
        &[
            TraitData::Method {
                is_static: false,
                name: "addListener",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "browse",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "cancel",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: false,
                name: "creationDate",
                type_: "Date",
            },
            TraitData::Variable {
                is_static: false,
                name: "creator",
                type_: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "download",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "modificationDate",
                type_: "Date",
            },
            TraitData::Variable {
                is_static: false,
                name: "name",
                type_: "String",
            },
            TraitData::Variable {
                is_static: false,
                name: "postData",
                type_: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "removeListener",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "size",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: false,
                name: "type",
                type_: "String",
            },
            TraitData::Method {
                is_static: false,
                name: "upload",
                return_type: "Boolean",
            },
        ],
    ),
    (
        "flash.net.FileReferenceList",
        &[
            TraitData::Method {
                is_static: false,
                name: "addListener",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "browse",
                return_type: "Boolean",
            },
            TraitData::Variable {
                is_static: false,
                name: "fileList",
                type_: "Array",
            },
            TraitData::Method {
                is_static: false,
                name: "removeListener",
                return_type: "Boolean",
            },
        ],
    ),
    (
        "flash.text.TextRenderer",
        &[
            TraitData::Variable {
                is_static: true,
                name: "displayMode",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "maxLevel",
                type_: "Number",
            },
            TraitData::Method {
                is_static: true,
                name: "setAdvancedAntialiasingTable",
                return_type: "Void",
            },
        ],
    ),
    (
        "mx.lang.Locale",
        &[
            TraitData::Method {
                is_static: true,
                name: "addDelayedInstance",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: true,
                name: "addXMLPath",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: true,
                name: "autoReplace",
                type_: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "checkXMLStatus",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "getDefaultLang",
                return_type: "String",
            },
            TraitData::Method {
                is_static: true,
                name: "initialize",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: true,
                name: "languageCodeArray",
                type_: "Array",
            },
            TraitData::Method {
                is_static: true,
                name: "loadLanguageXML",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: true,
                name: "loadString",
                return_type: "String",
            },
            TraitData::Method {
                is_static: true,
                name: "loadStringEx",
                return_type: "String",
            },
            TraitData::Method {
                is_static: true,
                name: "setDefaultLang",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: true,
                name: "setLoadCallback",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: true,
                name: "setString",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: true,
                name: "stringIDArray",
                type_: "Array",
            },
        ],
    ),
    (
        "System.capabilities",
        &[
            TraitData::Variable {
                is_static: true,
                name: "avHardwareDisable",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "hasAccessibility",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "hasAudio",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "hasAudioEncoder",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "hasEmbeddedVideo",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "hasIME",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "hasMP3",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "hasPrinting",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "hasScreenBroadcast",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "hasScreenPlayback",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "hasStreamingAudio",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "hasStreamingVideo",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "hasVideoEncoder",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "isDebugger",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "language",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "localFileReadDisable",
                type_: "Boolean",
            },
            TraitData::Variable {
                is_static: true,
                name: "manufacturer",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "os",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "pixelAspectRatio",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "playerType",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "screenColor",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "screenDPI",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "screenResolutionX",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "screenResolutionY",
                type_: "Number",
            },
            TraitData::Variable {
                is_static: true,
                name: "serverString",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "version",
                type_: "String",
            },
        ],
    ),
    (
        "System.IME",
        &[
            TraitData::Variable {
                is_static: true,
                name: "ALPHANUMERIC_FULL",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "ALPHANUMERIC_HALF",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "CHINESE",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "JAPANESE_HIRAGANA",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "JAPANESE_KATAKANA_FULL",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "JAPANESE_KATAKANA_HALF",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "KOREAN",
                type_: "String",
            },
            TraitData::Variable {
                is_static: true,
                name: "UNKNOWN",
                type_: "String",
            },
            TraitData::Method {
                is_static: true,
                name: "addListener",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: true,
                name: "doConversion",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "getConversionMode",
                return_type: "String",
            },
            TraitData::Method {
                is_static: true,
                name: "getEnabled",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "removeListener",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "setCompositionString",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "setConversionMode",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: true,
                name: "setEnabled",
                return_type: "Boolean",
            },
        ],
    ),
    (
        "System.security",
        &[
            TraitData::Method {
                is_static: true,
                name: "allowDomain",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: true,
                name: "allowInsecureDomain",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: true,
                name: "loadPolicyFile",
                return_type: "Void",
            },
            TraitData::Variable {
                is_static: true,
                name: "sandboxType",
                type_: "String",
            },
        ],
    ),
    (
        "TextField.StyleSheet",
        &[
            TraitData::Method {
                is_static: false,
                name: "clear",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "getStyle",
                return_type: "Object",
            },
            TraitData::Method {
                is_static: false,
                name: "getStyleNames",
                return_type: "Array",
            },
            TraitData::Method {
                is_static: false,
                name: "load",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "parseCSS",
                return_type: "Boolean",
            },
            TraitData::Method {
                is_static: false,
                name: "setStyle",
                return_type: "Void",
            },
            TraitData::Method {
                is_static: false,
                name: "transform",
                return_type: "TextFormat",
            },
        ],
    ),
];

/// Builtin class inheritance (Java `classInheritance`).
pub const CLASS_INHERITANCE: &[(&str, &[&str])] = &[
    ("Accessibility", &["Object"]),
    ("Array", &["Object"]),
    ("AsBroadcaster", &["Object"]),
    ("Boolean", &["Object"]),
    ("Button", &["Object"]),
    ("Camera", &["Object"]),
    ("Color", &["Object"]),
    ("ContextMenu", &["Object"]),
    ("ContextMenuItem", &["Object"]),
    ("CustomActions", &["Object"]),
    ("Date", &["Object"]),
    ("Error", &["Object"]),
    ("Function", &["Object"]),
    ("Key", &["Object"]),
    ("LoadVars", &["Object"]),
    ("LocalConnection", &["Object"]),
    ("Math", &["Object"]),
    ("Microphone", &["Object"]),
    ("Mouse", &["Object"]),
    ("MovieClip", &["Object"]),
    ("MovieClipLoader", &["Object"]),
    ("NetConnection", &["Object"]),
    ("NetStream", &["Object"]),
    ("Number", &["Object"]),
    ("PrintJob", &["Object"]),
    ("Selection", &["Object"]),
    ("SharedObject", &["Object"]),
    ("Sound", &["Object"]),
    ("Stage", &["Object"]),
    ("String", &["Object"]),
    ("System", &["Object"]),
    ("System.IME", &["Object"]),
    ("System.capabilities", &["Object"]),
    ("System.security", &["Object"]),
    ("TextField", &["Object"]),
    ("TextField.StyleSheet", &["Object"]),
    ("TextFormat", &["Object"]),
    ("TextSnapshot", &["Object"]),
    ("Video", &["Object"]),
    ("XML", &["XMLNode", "Object"]),
    ("XMLNode", &["Object"]),
    ("XMLSocket", &["Object"]),
    ("XMLUI", &["Object"]),
    ("arguments", &["Object"]),
    ("flash.display.BitmapData", &["Object"]),
    ("flash.external.ExternalInterface", &["Object"]),
    (
        "flash.filters.BevelFilter",
        &["flash.filters.BitmapFilter", "Object"],
    ),
    ("flash.filters.BitmapFilter", &["Object"]),
    (
        "flash.filters.BlurFilter",
        &["flash.filters.BitmapFilter", "Object"],
    ),
    (
        "flash.filters.ColorMatrixFilter",
        &["flash.filters.BitmapFilter", "Object"],
    ),
    (
        "flash.filters.ConvolutionFilter",
        &["flash.filters.BitmapFilter", "Object"],
    ),
    (
        "flash.filters.DisplacementMapFilter",
        &["flash.filters.BitmapFilter", "Object"],
    ),
    (
        "flash.filters.DropShadowFilter",
        &["flash.filters.BitmapFilter", "Object"],
    ),
    (
        "flash.filters.GlowFilter",
        &["flash.filters.BitmapFilter", "Object"],
    ),
    (
        "flash.filters.GradientBevelFilter",
        &["flash.filters.BitmapFilter", "Object"],
    ),
    (
        "flash.filters.GradientGlowFilter",
        &["flash.filters.BitmapFilter", "Object"],
    ),
    ("flash.geom.ColorTransform", &["Object"]),
    ("flash.geom.Matrix", &["Object"]),
    ("flash.geom.Point", &["Object"]),
    ("flash.geom.Rectangle", &["Object"]),
    ("flash.geom.Transform", &["Object"]),
    ("flash.net.FileReference", &["Object"]),
    ("flash.net.FileReferenceList", &["Object"]),
    ("flash.text.TextRenderer", &["Object"]),
    ("mx.lang.Locale", &["Object"]),
];
