use crate::draw::DrawKind;

pub struct Scene {
    pub main: Rc<DrawKind>,
    pub rest: Vec<Rc<DrawKind>>,
}

pub fn render_one(item: &DrawKind) -> &DrawKind {
    item
}

pub fn count(items: &[Rc<DrawKind>]) -> usize {
    items.len()
}
