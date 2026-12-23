pub fn draw_all(items: &[Item], canvas: &mut Canvas) {
    for item in items {
        dispatch::draw(&item, canvas, 2);
    }
    canvas.reset();
    dispatch::draw(&helper, );
}
