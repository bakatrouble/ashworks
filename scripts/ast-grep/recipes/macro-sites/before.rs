pub fn plain(item: &Item) -> i32 {
    item.measure()
}

pub fn via_invocation(item: &Item) -> i32 {
    measure!(item.measure())
}

macro_rules! make_measurer {
    ($x:expr) => {
        $x.measure()
    };
}

pub fn via_definition(item: &Item) -> i32 {
    make_measurer!(item)
}
