pub fn draw_all(items: &[Item], canvas: &mut Canvas) {
    for item in items {
        dispatch::draw(&item, canvas, 2);
    }
    canvas.reset();
    dispatch::draw(&helper);
}

pub fn draw_shared(item_ref: &Item, canvas: &mut Canvas) {
    dispatch::draw(&item_ref, canvas, 3);
    dispatch::draw(&raw_item(), canvas, 4);
    dispatch::draw(&raw_item());
}
