package {
import flash.display.Sprite;
public class As3wdefaultargs00 extends Sprite {
public function As3wdefaultargs00() {
var h:Helper4 = new Helper4(4);
trace(h.sum() + ":" + h.sum(1) + ":" + h.sum(1, 2, 3) + ":" + Helper4.stat() + ":" + Helper4.stat(7));
}
}
}
