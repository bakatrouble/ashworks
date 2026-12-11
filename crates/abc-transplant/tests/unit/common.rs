// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared ABC fixtures for the abc-transplant integration tests.
//!
//! Each test binary uses a subset; unused helpers in any one binary are
//! expected.
#![allow(dead_code, reason = "shared fixtures: each test binary uses a subset")]
use swf::avm2::types::{Class, Index, Method, MethodBody, MethodFlags, Multiname, Namespace};

pub fn idx_string(v: u32) -> Index<String> {
    Index::new(v)
}

pub fn idx_ns(v: u32) -> Index<Namespace> {
    Index::new(v)
}

pub fn idx_mn(v: u32) -> Index<Multiname> {
    Index::new(v)
}

pub fn idx_method(v: u32) -> Index<Method> {
    Index::new(v)
}

pub fn idx_class(v: u32) -> Index<Class> {
    Index::new(v)
}

pub fn method(name: u32) -> Method {
    Method {
        name: idx_string(name),
        params: vec![],
        return_type: idx_mn(0),
        flags: MethodFlags::empty(),
        body: None,
    }
}

pub fn body(m: u32, code: Vec<u8>) -> MethodBody {
    MethodBody {
        method: idx_method(m),
        max_stack: 1,
        num_locals: 1,
        init_scope_depth: 0,
        max_scope_depth: 1,
        code,
        exceptions: vec![],
        traits: vec![],
    }
}
