use crate::draw::Draw;

pub struct Scene {
    pub main: Box<dyn Draw>,
    pub rest: Vec<Box<dyn Draw>>,
}

pub fn render_one(item: &dyn Draw) -> &dyn Draw {
    item
}

pub fn count(items: &[Box<dyn Draw>]) -> usize {
    items.len()
}
