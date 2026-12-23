pub fn draw_all(items: &[Item], canvas: &mut Canvas) {
    for item in items {
        item.draw(canvas, 2);
    }
    canvas.reset();
    helper.draw();
}

pub fn draw_shared(item_ref: &Item, canvas: &mut Canvas) {
    item_ref.draw(canvas, 3);
    (&raw_item()).draw(canvas, 4);
    (&raw_item()).draw();
}
