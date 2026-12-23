use std::rc::Rc;
use crate::dispatch;

pub fn make() -> Rc<Item> {
    Rc::new(Item)
}
