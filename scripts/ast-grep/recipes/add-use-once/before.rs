use std::rc::Rc;

pub fn make() -> Rc<Item> {
    Rc::new(Item)
}
