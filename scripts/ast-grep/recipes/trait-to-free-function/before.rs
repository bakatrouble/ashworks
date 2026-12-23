pub fn draw_all(items: &[Item], canvas: &mut Canvas) {
    for item in items {
        item.draw(canvas, 2);
    }
    canvas.reset();
    helper.draw();
}
