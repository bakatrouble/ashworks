package {
import flash.display.Sprite;
public class As3wnamespacesx00 extends Sprite {
public function As3wnamespacesx00() {
use namespace nsP;
use namespace nsQ;
var a:H1 = new H1();
var b:H2 = new H2();
trace(a.get() + ":" + b.nsQ::get() + ":" + a.nsP::get());
}
}
}
