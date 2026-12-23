pub fn render(ctx: &Ctx, title: &str, count: u32) -> String { format!("{title}:{count}") }

pub fn demo(ctx: &Ctx) {
    let a = render(ctx, "x", 1);
    let b = render(ctx, "y", 2);
}
