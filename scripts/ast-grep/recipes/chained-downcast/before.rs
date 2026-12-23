pub fn lookup_simple(item: &Item) -> Option<&Foo> {
    item.as_any().downcast_ref::<Foo>()
}

pub fn lookup_nested(item: &Item) -> Option<&Bar> {
    item.as_any()
        .downcast_ref::<Foo>()
        .as_any()
        .downcast_ref::<Bar>()
}

pub fn lookup_commented(item: &Item) -> Option<&Bar> {
    // leading comment stays outside the matched span
    item.as_any() // trailing comment inside the chain span
        .downcast_ref::<Bar>()
}

pub fn lookup_other(item: &Item) -> Option<&Foo> {
    item.as_any().downcast::<Foo>()
}
