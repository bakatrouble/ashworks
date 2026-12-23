pub fn render(title: &str, count: u32) -> String {
    format!("{title}:{count}")
}

pub fn demo(ctx: &Ctx) {
    let a = render("x", 1);
    let b = render("y", 2);
}
