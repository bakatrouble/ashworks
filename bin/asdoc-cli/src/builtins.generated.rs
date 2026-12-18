//! Embedded ASC-context builtin member tables.
//!
//! GENERATED FILE — do not edit by hand. Generated from the
//! playerGlobal 27.0 `library.swf` ABC traits of
//! `frameworks/libs/player/27.0/playerglobal.swc` (Flex SDK
//! 4.16.1 binary distribution) with the throwaway generator
//! sketched in `docs/workflow/asdoc.md` (flex-swc split
//! instance/static harvest, public-namespace traits only:
//! namespace kinds 0x08 (public) and 0x16 (package)).
//! Trait kind codes: 0 method, 1 getter, 2 setter, 3 field.
//! `dynamic` mirrors the ABC sealed flag (unsealed =
//! dynamic, ASC `AbcParser.java:781,836`). `Null` and `void`
//! are ASC Context types with no ABC traits
//! (`Context.java:1084-1114`). Runtime-loaded SWC tables
//! override these entries per type (see `builtins.rs`).

#[derive(Clone, Copy, Debug)]
pub(crate) struct EmbeddedMember {
    pub(crate) name: &'static str,
    pub(crate) ty: &'static str,
    pub(crate) kind: u8,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct EmbeddedType {
    pub(crate) key: &'static str,
    pub(crate) dynamic: bool,
    pub(crate) supers: &'static [&'static str],
    pub(crate) instance: &'static [EmbeddedMember],
    pub(crate) statics: &'static [EmbeddedMember],
}

pub(crate) const EMBEDDED_TYPES: &[EmbeddedType] = &[
    EmbeddedType {
        key: "Array",
        dynamic: true,
        supers: &["Object"],
        instance: &[
            EmbeddedMember {
                name: "concat",
                ty: "Array",
                kind: 0,
            },
            EmbeddedMember {
                name: "every",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "filter",
                ty: "Array",
                kind: 0,
            },
            EmbeddedMember {
                name: "forEach",
                ty: "void",
                kind: 0,
            },
            EmbeddedMember {
                name: "indexOf",
                ty: "int",
                kind: 0,
            },
            EmbeddedMember {
                name: "insertAt",
                ty: "void",
                kind: 0,
            },
            EmbeddedMember {
                name: "join",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "lastIndexOf",
                ty: "int",
                kind: 0,
            },
            EmbeddedMember {
                name: "length",
                ty: "uint",
                kind: 1,
            },
            EmbeddedMember {
                name: "map",
                ty: "Array",
                kind: 0,
            },
            EmbeddedMember {
                name: "pop",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "push",
                ty: "uint",
                kind: 0,
            },
            EmbeddedMember {
                name: "removeAt",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "reverse",
                ty: "Array",
                kind: 0,
            },
            EmbeddedMember {
                name: "shift",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "slice",
                ty: "Array",
                kind: 0,
            },
            EmbeddedMember {
                name: "some",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "sort",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "sortOn",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "splice",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "unshift",
                ty: "uint",
                kind: 0,
            },
        ],
        statics: &[
            EmbeddedMember {
                name: "CASEINSENSITIVE",
                ty: "uint",
                kind: 3,
            },
            EmbeddedMember {
                name: "DESCENDING",
                ty: "uint",
                kind: 3,
            },
            EmbeddedMember {
                name: "NUMERIC",
                ty: "uint",
                kind: 3,
            },
            EmbeddedMember {
                name: "RETURNINDEXEDARRAY",
                ty: "uint",
                kind: 3,
            },
            EmbeddedMember {
                name: "UNIQUESORT",
                ty: "uint",
                kind: 3,
            },
            EmbeddedMember {
                name: "length",
                ty: "int",
                kind: 3,
            },
        ],
    },
    EmbeddedType {
        key: "Boolean",
        dynamic: false,
        supers: &["Object"],
        instance: &[
            EmbeddedMember {
                name: "toString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "valueOf",
                ty: "Boolean",
                kind: 0,
            },
        ],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "int",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "Class",
        dynamic: true,
        supers: &["Object"],
        instance: &[EmbeddedMember {
            name: "prototype",
            ty: "*",
            kind: 1,
        }],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "int",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "Date",
        dynamic: true,
        supers: &["Object"],
        instance: &[
            EmbeddedMember {
                name: "date",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "dateUTC",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "day",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "dayUTC",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "fullYear",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "fullYearUTC",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "getDate",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getDay",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getFullYear",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getHours",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getMilliseconds",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getMinutes",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getMonth",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getSeconds",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getTime",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getTimezoneOffset",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getUTCDate",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getUTCDay",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getUTCFullYear",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getUTCHours",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getUTCMilliseconds",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getUTCMinutes",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getUTCMonth",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "getUTCSeconds",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "hours",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "hoursUTC",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "milliseconds",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "millisecondsUTC",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "minutes",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "minutesUTC",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "month",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "monthUTC",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "seconds",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "secondsUTC",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "setDate",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "setFullYear",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "setHours",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "setMilliseconds",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "setMinutes",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "setMonth",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "setSeconds",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "setTime",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "setUTCDate",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "setUTCFullYear",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "setUTCHours",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "setUTCMilliseconds",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "setUTCMinutes",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "setUTCMonth",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "setUTCSeconds",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "time",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "timezoneOffset",
                ty: "Number",
                kind: 1,
            },
            EmbeddedMember {
                name: "toDateString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toLocaleDateString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toLocaleString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toLocaleTimeString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toTimeString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toUTCString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "valueOf",
                ty: "Number",
                kind: 0,
            },
        ],
        statics: &[
            EmbeddedMember {
                name: "UTC",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "length",
                ty: "int",
                kind: 3,
            },
            EmbeddedMember {
                name: "parse",
                ty: "Number",
                kind: 0,
            },
        ],
    },
    EmbeddedType {
        key: "Error",
        dynamic: true,
        supers: &["Object"],
        instance: &[
            EmbeddedMember {
                name: "errorID",
                ty: "int",
                kind: 1,
            },
            EmbeddedMember {
                name: "getStackTrace",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "message",
                ty: "*",
                kind: 3,
            },
            EmbeddedMember {
                name: "name",
                ty: "*",
                kind: 3,
            },
        ],
        statics: &[
            EmbeddedMember {
                name: "getErrorMessage",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "length",
                ty: "int",
                kind: 3,
            },
            EmbeddedMember {
                name: "throwError",
                ty: "*",
                kind: 0,
            },
        ],
    },
    EmbeddedType {
        key: "ArgumentError",
        dynamic: true,
        supers: &["Error"],
        instance: &[],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "int",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "DefinitionError",
        dynamic: true,
        supers: &["Error"],
        instance: &[],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "int",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "EvalError",
        dynamic: true,
        supers: &["Error"],
        instance: &[],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "int",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "RangeError",
        dynamic: true,
        supers: &["Error"],
        instance: &[],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "int",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "ReferenceError",
        dynamic: true,
        supers: &["Error"],
        instance: &[],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "int",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "SecurityError",
        dynamic: true,
        supers: &["Error"],
        instance: &[],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "int",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "SyntaxError",
        dynamic: true,
        supers: &["Error"],
        instance: &[],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "int",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "TypeError",
        dynamic: true,
        supers: &["Error"],
        instance: &[],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "int",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "URIError",
        dynamic: true,
        supers: &["Error"],
        instance: &[],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "int",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "VerifyError",
        dynamic: true,
        supers: &["Error"],
        instance: &[],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "int",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "Function",
        dynamic: true,
        supers: &["Object"],
        instance: &[
            EmbeddedMember {
                name: "apply",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "call",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "length",
                ty: "int",
                kind: 1,
            },
            EmbeddedMember {
                name: "prototype",
                ty: "*",
                kind: 1,
            },
        ],
        statics: &[
            EmbeddedMember {
                name: "createEmptyFunction",
                ty: "Function",
                kind: 0,
            },
            EmbeddedMember {
                name: "length",
                ty: "int",
                kind: 3,
            },
        ],
    },
    EmbeddedType {
        key: "int",
        dynamic: false,
        supers: &["Object"],
        instance: &[
            EmbeddedMember {
                name: "toExponential",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toFixed",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toPrecision",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "valueOf",
                ty: "int",
                kind: 0,
            },
        ],
        statics: &[
            EmbeddedMember {
                name: "MAX_VALUE",
                ty: "int",
                kind: 3,
            },
            EmbeddedMember {
                name: "MIN_VALUE",
                ty: "int",
                kind: 3,
            },
            EmbeddedMember {
                name: "length",
                ty: "int",
                kind: 3,
            },
        ],
    },
    EmbeddedType {
        key: "uint",
        dynamic: false,
        supers: &["Object"],
        instance: &[
            EmbeddedMember {
                name: "toExponential",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toFixed",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toPrecision",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "valueOf",
                ty: "uint",
                kind: 0,
            },
        ],
        statics: &[
            EmbeddedMember {
                name: "MAX_VALUE",
                ty: "uint",
                kind: 3,
            },
            EmbeddedMember {
                name: "MIN_VALUE",
                ty: "uint",
                kind: 3,
            },
            EmbeddedMember {
                name: "length",
                ty: "int",
                kind: 3,
            },
        ],
    },
    EmbeddedType {
        key: "Number",
        dynamic: false,
        supers: &["Object"],
        instance: &[
            EmbeddedMember {
                name: "toExponential",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toFixed",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toPrecision",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "valueOf",
                ty: "Number",
                kind: 0,
            },
        ],
        statics: &[
            EmbeddedMember {
                name: "E",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "LN10",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "LN2",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "LOG10E",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "LOG2E",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "MAX_VALUE",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "MIN_VALUE",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "NEGATIVE_INFINITY",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "NaN",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "PI",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "POSITIVE_INFINITY",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "SQRT1_2",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "SQRT2",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "abs",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "acos",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "asin",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "atan",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "atan2",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "ceil",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "cos",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "exp",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "floor",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "length",
                ty: "int",
                kind: 3,
            },
            EmbeddedMember {
                name: "log",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "max",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "min",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "pow",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "random",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "round",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "sin",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "sqrt",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "tan",
                ty: "Number",
                kind: 0,
            },
        ],
    },
    EmbeddedType {
        key: "Object",
        dynamic: true,
        supers: &[],
        instance: &[
            EmbeddedMember {
                name: "hasOwnProperty",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "isPrototypeOf",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "propertyIsEnumerable",
                ty: "Boolean",
                kind: 0,
            },
        ],
        statics: &[
            EmbeddedMember {
                name: "_init",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "length",
                ty: "int",
                kind: 3,
            },
        ],
    },
    EmbeddedType {
        key: "RegExp",
        dynamic: true,
        supers: &["Object"],
        instance: &[
            EmbeddedMember {
                name: "dotall",
                ty: "Boolean",
                kind: 1,
            },
            EmbeddedMember {
                name: "exec",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "extended",
                ty: "Boolean",
                kind: 1,
            },
            EmbeddedMember {
                name: "global",
                ty: "Boolean",
                kind: 1,
            },
            EmbeddedMember {
                name: "ignoreCase",
                ty: "Boolean",
                kind: 1,
            },
            EmbeddedMember {
                name: "lastIndex",
                ty: "int",
                kind: 1,
            },
            EmbeddedMember {
                name: "multiline",
                ty: "Boolean",
                kind: 1,
            },
            EmbeddedMember {
                name: "source",
                ty: "String",
                kind: 1,
            },
            EmbeddedMember {
                name: "test",
                ty: "Boolean",
                kind: 0,
            },
        ],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "int",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "String",
        dynamic: false,
        supers: &["Object"],
        instance: &[
            EmbeddedMember {
                name: "charAt",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "charCodeAt",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "concat",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "indexOf",
                ty: "int",
                kind: 0,
            },
            EmbeddedMember {
                name: "lastIndexOf",
                ty: "int",
                kind: 0,
            },
            EmbeddedMember {
                name: "length",
                ty: "int",
                kind: 1,
            },
            EmbeddedMember {
                name: "localeCompare",
                ty: "int",
                kind: 0,
            },
            EmbeddedMember {
                name: "match",
                ty: "Array",
                kind: 0,
            },
            EmbeddedMember {
                name: "replace",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "search",
                ty: "int",
                kind: 0,
            },
            EmbeddedMember {
                name: "slice",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "split",
                ty: "Array",
                kind: 0,
            },
            EmbeddedMember {
                name: "substr",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "substring",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toLocaleLowerCase",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toLocaleUpperCase",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toLowerCase",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toUpperCase",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "valueOf",
                ty: "String",
                kind: 0,
            },
        ],
        statics: &[
            EmbeddedMember {
                name: "fromCharCode",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "length",
                ty: "int",
                kind: 3,
            },
        ],
    },
    EmbeddedType {
        key: "XML",
        dynamic: true,
        supers: &["Object"],
        instance: &[
            EmbeddedMember {
                name: "addNamespace",
                ty: "XML",
                kind: 0,
            },
            EmbeddedMember {
                name: "appendChild",
                ty: "XML",
                kind: 0,
            },
            EmbeddedMember {
                name: "attribute",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "attributes",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "child",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "childIndex",
                ty: "int",
                kind: 0,
            },
            EmbeddedMember {
                name: "children",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "comments",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "contains",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "copy",
                ty: "XML",
                kind: 0,
            },
            EmbeddedMember {
                name: "descendants",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "elements",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "hasComplexContent",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "hasOwnProperty",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "hasSimpleContent",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "inScopeNamespaces",
                ty: "Array",
                kind: 0,
            },
            EmbeddedMember {
                name: "insertChildAfter",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "insertChildBefore",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "length",
                ty: "int",
                kind: 0,
            },
            EmbeddedMember {
                name: "localName",
                ty: "Object",
                kind: 0,
            },
            EmbeddedMember {
                name: "name",
                ty: "Object",
                kind: 0,
            },
            EmbeddedMember {
                name: "namespace",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "namespaceDeclarations",
                ty: "Array",
                kind: 0,
            },
            EmbeddedMember {
                name: "nodeKind",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "normalize",
                ty: "XML",
                kind: 0,
            },
            EmbeddedMember {
                name: "notification",
                ty: "Function",
                kind: 0,
            },
            EmbeddedMember {
                name: "parent",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "prependChild",
                ty: "XML",
                kind: 0,
            },
            EmbeddedMember {
                name: "processingInstructions",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "propertyIsEnumerable",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "removeNamespace",
                ty: "XML",
                kind: 0,
            },
            EmbeddedMember {
                name: "replace",
                ty: "XML",
                kind: 0,
            },
            EmbeddedMember {
                name: "setChildren",
                ty: "XML",
                kind: 0,
            },
            EmbeddedMember {
                name: "setLocalName",
                ty: "void",
                kind: 0,
            },
            EmbeddedMember {
                name: "setName",
                ty: "void",
                kind: 0,
            },
            EmbeddedMember {
                name: "setNamespace",
                ty: "void",
                kind: 0,
            },
            EmbeddedMember {
                name: "setNotification",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "text",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "toJSON",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "toString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toXMLString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "valueOf",
                ty: "XML",
                kind: 0,
            },
        ],
        statics: &[
            EmbeddedMember {
                name: "defaultSettings",
                ty: "Object",
                kind: 0,
            },
            EmbeddedMember {
                name: "ignoreComments",
                ty: "Boolean",
                kind: 1,
            },
            EmbeddedMember {
                name: "ignoreProcessingInstructions",
                ty: "Boolean",
                kind: 1,
            },
            EmbeddedMember {
                name: "ignoreWhitespace",
                ty: "Boolean",
                kind: 1,
            },
            EmbeddedMember {
                name: "length",
                ty: "*",
                kind: 3,
            },
            EmbeddedMember {
                name: "prettyIndent",
                ty: "int",
                kind: 1,
            },
            EmbeddedMember {
                name: "prettyPrinting",
                ty: "Boolean",
                kind: 1,
            },
            EmbeddedMember {
                name: "setSettings",
                ty: "void",
                kind: 0,
            },
            EmbeddedMember {
                name: "settings",
                ty: "Object",
                kind: 0,
            },
        ],
    },
    EmbeddedType {
        key: "XMLList",
        dynamic: true,
        supers: &["Object"],
        instance: &[
            EmbeddedMember {
                name: "addNamespace",
                ty: "XML",
                kind: 0,
            },
            EmbeddedMember {
                name: "appendChild",
                ty: "XML",
                kind: 0,
            },
            EmbeddedMember {
                name: "attribute",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "attributes",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "child",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "childIndex",
                ty: "int",
                kind: 0,
            },
            EmbeddedMember {
                name: "children",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "comments",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "contains",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "copy",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "descendants",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "elements",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "hasComplexContent",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "hasOwnProperty",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "hasSimpleContent",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "inScopeNamespaces",
                ty: "Array",
                kind: 0,
            },
            EmbeddedMember {
                name: "insertChildAfter",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "insertChildBefore",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "length",
                ty: "int",
                kind: 0,
            },
            EmbeddedMember {
                name: "localName",
                ty: "Object",
                kind: 0,
            },
            EmbeddedMember {
                name: "name",
                ty: "Object",
                kind: 0,
            },
            EmbeddedMember {
                name: "namespace",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "namespaceDeclarations",
                ty: "Array",
                kind: 0,
            },
            EmbeddedMember {
                name: "nodeKind",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "normalize",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "parent",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "prependChild",
                ty: "XML",
                kind: 0,
            },
            EmbeddedMember {
                name: "processingInstructions",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "propertyIsEnumerable",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "removeNamespace",
                ty: "XML",
                kind: 0,
            },
            EmbeddedMember {
                name: "replace",
                ty: "XML",
                kind: 0,
            },
            EmbeddedMember {
                name: "setChildren",
                ty: "XML",
                kind: 0,
            },
            EmbeddedMember {
                name: "setLocalName",
                ty: "void",
                kind: 0,
            },
            EmbeddedMember {
                name: "setName",
                ty: "void",
                kind: 0,
            },
            EmbeddedMember {
                name: "setNamespace",
                ty: "void",
                kind: 0,
            },
            EmbeddedMember {
                name: "text",
                ty: "XMLList",
                kind: 0,
            },
            EmbeddedMember {
                name: "toJSON",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "toString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toXMLString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "valueOf",
                ty: "XMLList",
                kind: 0,
            },
        ],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "*",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "Namespace",
        dynamic: false,
        supers: &["Object"],
        instance: &[
            EmbeddedMember {
                name: "prefix",
                ty: "*",
                kind: 1,
            },
            EmbeddedMember {
                name: "toString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "uri",
                ty: "String",
                kind: 1,
            },
            EmbeddedMember {
                name: "valueOf",
                ty: "String",
                kind: 0,
            },
        ],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "*",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "QName",
        dynamic: false,
        supers: &["Object"],
        instance: &[
            EmbeddedMember {
                name: "localName",
                ty: "String",
                kind: 1,
            },
            EmbeddedMember {
                name: "toString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "uri",
                ty: "*",
                kind: 1,
            },
            EmbeddedMember {
                name: "valueOf",
                ty: "QName",
                kind: 0,
            },
        ],
        statics: &[EmbeddedMember {
            name: "length",
            ty: "*",
            kind: 3,
        }],
    },
    EmbeddedType {
        key: "Math",
        dynamic: false,
        supers: &["Object"],
        instance: &[],
        statics: &[
            EmbeddedMember {
                name: "E",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "LN10",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "LN2",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "LOG10E",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "LOG2E",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "PI",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "SQRT1_2",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "SQRT2",
                ty: "Number",
                kind: 3,
            },
            EmbeddedMember {
                name: "abs",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "acos",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "asin",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "atan",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "atan2",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "ceil",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "cos",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "exp",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "floor",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "log",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "max",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "min",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "pow",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "random",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "round",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "sin",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "sqrt",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "tan",
                ty: "Number",
                kind: 0,
            },
        ],
    },
    EmbeddedType {
        key: "__AS3__.vec.Vector$object",
        dynamic: true,
        supers: &["Object"],
        instance: &[
            EmbeddedMember {
                name: "concat",
                ty: "__AS3__.vec.Vector$object",
                kind: 0,
            },
            EmbeddedMember {
                name: "every",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "filter",
                ty: "__AS3__.vec.Vector$object",
                kind: 0,
            },
            EmbeddedMember {
                name: "fixed",
                ty: "*",
                kind: 2,
            },
            EmbeddedMember {
                name: "forEach",
                ty: "void",
                kind: 0,
            },
            EmbeddedMember {
                name: "indexOf",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "insertAt",
                ty: "void",
                kind: 0,
            },
            EmbeddedMember {
                name: "join",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "lastIndexOf",
                ty: "Number",
                kind: 0,
            },
            EmbeddedMember {
                name: "length",
                ty: "uint",
                kind: 1,
            },
            EmbeddedMember {
                name: "map",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "pop",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "push",
                ty: "uint",
                kind: 0,
            },
            EmbeddedMember {
                name: "removeAt",
                ty: "Object",
                kind: 0,
            },
            EmbeddedMember {
                name: "reverse",
                ty: "__AS3__.vec.Vector$object",
                kind: 0,
            },
            EmbeddedMember {
                name: "shift",
                ty: "*",
                kind: 0,
            },
            EmbeddedMember {
                name: "slice",
                ty: "__AS3__.vec.Vector$object",
                kind: 0,
            },
            EmbeddedMember {
                name: "some",
                ty: "Boolean",
                kind: 0,
            },
            EmbeddedMember {
                name: "sort",
                ty: "__AS3__.vec.Vector$object",
                kind: 0,
            },
            EmbeddedMember {
                name: "splice",
                ty: "__AS3__.vec.Vector$object",
                kind: 0,
            },
            EmbeddedMember {
                name: "toLocaleString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "toString",
                ty: "String",
                kind: 0,
            },
            EmbeddedMember {
                name: "unshift",
                ty: "uint",
                kind: 0,
            },
        ],
        statics: &[],
    },
    EmbeddedType {
        key: "Null",
        dynamic: false,
        supers: &[],
        instance: &[],
        statics: &[],
    },
    EmbeddedType {
        key: "void",
        dynamic: false,
        supers: &[],
        instance: &[],
        statics: &[],
    },
];
