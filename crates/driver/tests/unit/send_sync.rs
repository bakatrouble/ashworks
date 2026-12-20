//! Production shared state stays `Send + Sync` (
//! re-audit): every real sub-compiler adapter can be shared by
//! reference across rayon workers (the batch hooks fan out over
//! `&self`), and the SWC libpath/cache types the hooks read are
//! safe to share. Test doubles in this suite are exempt: they
//! only ever run on the serial path (they implement no batch
//! hook), so their `Rc<RefCell<…>>` logs never block a pool.

use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{FxgAdapter, I18nAdapter, SwcAdapter};
use flex_resolve::SwcLibpath;

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn production_adapters_are_send_sync() {
    assert_send_sync::<AscAdapter>();
    assert_send_sync::<MxmlAdapter>();
    assert_send_sync::<CssAdapter>();
    assert_send_sync::<FxgAdapter>();
    assert_send_sync::<I18nAdapter>();
    assert_send_sync::<SwcAdapter>();
    assert_send_sync::<SwcLibpath>();
    assert_send_sync::<flex_resolve::resolve::AbcCache>();
}
